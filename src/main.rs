#![no_std]
#![no_main]
// This is required to allow writing tests
#![cfg_attr(test, feature(custom_test_frameworks))]
#![cfg_attr(test, reexport_test_harness_main = "test_main")]
#![cfg_attr(test, test_runner(agb::test_runner::test_runner))]

use agb::{
    display::{
        GraphicsFrame, Priority,
        object::{Object, SpriteVram},
        tiled::{RegularBackground, RegularBackgroundSize, TileFormat, VRAM_MANAGER},
    },
    fixnum::{Vector2D, vec2},
    include_aseprite, include_background_gfx,
    input::ButtonController,
    sound::mixer::{Frequency, Mixer, SoundChannel},
};

use world::World;

// By default no_std crates don't get alloc, so you won't be able to use things like Vec
// until you declare the extern crate. `agb` provides an allocator so it will all work
extern crate alloc;

mod actions;
mod cell;
mod sound;
mod world;

include_aseprite!(pub mod sprites, "gfx/target.aseprite");

include_background_gfx!(
    mod background,
    "000000",
    INTRO_SCREEN => deduplicate "gfx/intro.aseprite",
);

const BOARD_WIDTH: i32 = 12;
const BOARD_HEIGHT: i32 = 8;

#[derive(PartialEq)]
enum GameState {
    Intro,
    Setup,
    Simulation,
}

struct Intro(RegularBackground);

impl Intro {
    fn new() -> Self {
        let mut bg = RegularBackground::new(
            Priority::P3,
            RegularBackgroundSize::Background32x32,
            TileFormat::FourBpp,
        );
        bg.fill_with(&background::INTRO_SCREEN);
        Intro(bg)
    }

    fn show(&self, frame: &mut GraphicsFrame) {
        self.0.show(frame);
    }
}

struct Game {
    state: GameState,
    intro: Intro,
    setup: Setup,
    simulation: Simulation,
}

impl Game {
    fn new() -> Self {
        Game {
            state: GameState::Intro,
            intro: Intro::new(),
            setup: Setup::new(),
            simulation: Simulation::new(),
        }
    }

    fn update(&mut self, btn_controller: &ButtonController, mixer: &mut Mixer) {
        self.state = match self.state {
            GameState::Intro => {
                if btn_controller.is_just_pressed(actions::START_GAME) {
                    GameState::Setup
                } else {
                    GameState::Intro
                }
            }
            GameState::Setup => {
                if btn_controller.is_just_pressed(actions::START_SIMULATION) {
                    self.simulation.setup(self.setup.world.clone());
                    GameState::Simulation
                } else {
                    GameState::Setup
                }
            }
            GameState::Simulation => {
                if btn_controller.is_just_pressed(actions::STOP_SIMULATION) {
                    self.simulation.running = false;
                    GameState::Setup
                } else {
                    GameState::Simulation
                }
            }
        };
        match self.state {
            GameState::Setup => self.setup.update(btn_controller, mixer),
            GameState::Simulation => self.simulation.update(btn_controller, mixer),
            _ => (),
        }
    }

    fn show(&self, frame: &mut GraphicsFrame) {
        match self.state {
            GameState::Intro => self.intro.show(frame),
            GameState::Setup => self.setup.show(frame),
            GameState::Simulation => self.simulation.show(frame),
        }
    }
}

struct Setup {
    world: World,
    selection: usize,
}

impl Setup {
    fn new() -> Self {
        Setup {
            world: world::empty_world(),
            selection: 0,
        }
    }

    fn slot(&self) -> Vector2D<i32> {
        vec2(
            self.selection as i32 % BOARD_WIDTH,
            self.selection as i32 / BOARD_WIDTH,
        )
    }

    fn set_selection(&mut self, slot: &Vector2D<i32>) {
        self.selection = world::get_index(slot);
    }

    fn update(&mut self, btn_controller: &ButtonController, mixer: &mut Mixer) {
        if btn_controller.is_just_pressed(actions::TOGGLE_CELL) {
            self.world[self.selection].toggle();
            let sound = if self.world[self.selection].is_live() {
                SoundChannel::new(sound::ON)
            } else {
                SoundChannel::new(sound::OFF)
            };
            mixer.play_sound(sound);
        }
        if btn_controller.is_just_pressed(actions::RIGHT) {
            let slot = self.slot() + vec2(1, 0);
            self.set_selection(&slot);
            mixer.play_sound(SoundChannel::new(sound::TICK));
        }
        if btn_controller.is_just_pressed(actions::LEFT) {
            let slot = self.slot() + vec2(-1, 0);
            self.set_selection(&slot);
            mixer.play_sound(SoundChannel::new(sound::TICK));
        }
        if btn_controller.is_just_pressed(actions::DOWN) {
            let slot = self.slot() + vec2(0, 1);
            self.set_selection(&slot);
            mixer.play_sound(SoundChannel::new(sound::TICK));
        }
        if btn_controller.is_just_pressed(actions::UP) {
            let slot = self.slot() + vec2(0, -1);
            self.set_selection(&slot);
            mixer.play_sound(SoundChannel::new(sound::TICK));
        }
        world::update_status(&mut self.world);
    }

    fn sprite(&self) -> SpriteVram {
        sprites::TARGET.sprite(0).into()
    }

    fn position(&self) -> Vector2D<i32> {
        let offset = (agb::display::WIDTH - 16 * BOARD_WIDTH) / 2;
        self.slot() * 16 + vec2(offset, 0 + 8)
    }

    fn show(&self, frame: &mut GraphicsFrame) {
        for cell in self.world.iter() {
            cell.show(frame);
        }
        Object::new(self.sprite())
            .set_pos(self.position())
            .set_priority(agb::display::Priority::P0)
            .show(frame);
    }
}

struct Simulation {
    world: World,
    counter: u32,
    running: bool,
}

impl Simulation {
    const STEP_FRAMES: u32 = 30;

    fn new() -> Self {
        Self {
            world: world::empty_world(),
            counter: 0,
            running: false,
        }
    }

    fn setup(&mut self, new_world: World) {
        self.world = new_world;
        self.running = true;
    }

    fn update(&mut self, button_controller: &ButtonController, mixer: &mut Mixer) {
        world::update_status(&mut self.world);
        if button_controller.is_just_pressed(actions::PAUSE_SIMULATION) {
            self.running = !self.running;
        }
        if !self.running {
            return;
        }
        self.counter += 1;
        if self.counter == Simulation::STEP_FRAMES {
            self.world = world::next_gen(&self.world);
            mixer.play_sound(SoundChannel::new(sound::TICK));
            self.counter = 0;
        }
    }

    fn show(&self, frame: &mut GraphicsFrame) {
        for cell in self.world.iter() {
            cell.show(frame);
        }
    }
}

#[agb::entry]
fn main(mut gba: agb::Gba) -> ! {
    VRAM_MANAGER.set_background_palettes(background::PALETTES);
    let mut gfx = gba.graphics.get();
    let mut btn_controller = ButtonController::new();
    let mut mixer = gba.mixer.mixer(Frequency::Hz18157);
    let mut game = Game::new();
    loop {
        btn_controller.update();
        let mut frame = gfx.frame();
        game.update(&btn_controller, &mut mixer);
        game.show(&mut frame);
        mixer.frame();
        frame.commit();
    }
}

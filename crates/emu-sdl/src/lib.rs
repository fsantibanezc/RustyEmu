pub mod draw;
pub mod input;
pub mod rewind;
pub mod savestate;
pub mod settings;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use emu_common::Console;
use input::InputConfig;
use rewind::RewindBuffer;
use settings::{AppSettings, AspectMode};
use sdl2::audio::{AudioQueue, AudioSpecDesired};
use sdl2::controller::{Button, GameController};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::Canvas;
use sdl2::video::Window;
use sdl2::EventPump;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitAction {
    Quit,
    ReturnToMenu,
}

pub struct RunConfig {
    pub rom_path: PathBuf,
    pub scale: u32,
    pub fullscreen: bool,
    pub no_audio: bool,
}

impl RunConfig {
    pub fn from_args(app_name: &str) -> Result<Self, String> {
        let mut args = std::env::args().skip(1);
        let mut rom_path: Option<PathBuf> = None;
        let mut scale: u32 = 3;
        let mut fullscreen = false;
        let mut no_audio = false;

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    return Err(format!(
                        "Usage: {app_name} <rom_path> [--scale N] [--fullscreen] [--no-audio]\n\n\
                         Controls:\n  \
                         D-Pad: Arrow Keys\n  \
                         B / A: Z / X\n  \
                         Y / X: A / S (SNES)\n  \
                         L / R: Q / W (SNES)\n  \
                         Start / Select: Enter / Right Shift (or Backspace)\n  \
                         F5 / F7: Save / Load State\n  \
                         F1: Reset | Space: Pause | Tab: Fast-Forward | F11: Fullscreen | Esc: Menu"
                    ));
                }
                "--scale" => {
                    let v = args
                        .next()
                        .ok_or_else(|| "--scale requires a number".to_string())?;
                    scale = v
                        .parse::<u32>()
                        .map_err(|_| format!("Invalid scale value: {v}"))?
                        .clamp(1, 8);
                }
                "--fullscreen" => fullscreen = true,
                "--no-audio" => no_audio = true,
                _ if arg.starts_with('-') => return Err(format!("Unknown option: {arg}")),
                _ => {
                    if rom_path.is_some() {
                        return Err(format!("Unexpected extra argument: {arg}"));
                    }
                    rom_path = Some(PathBuf::from(arg));
                }
            }
        }

        let rom_path = rom_path.ok_or_else(|| {
            format!("Missing ROM path. Run `{app_name} --help` for usage.")
        })?;

        Ok(Self {
            rom_path,
            scale,
            fullscreen,
            no_audio,
        })
    }
}

pub fn run_console<C: Console>(console: C, config: RunConfig) -> Result<(), String> {
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "0");
    let sdl = sdl2::init().map_err(|e| e.to_string())?;
    let video = sdl.video().map_err(|e| e.to_string())?;

    let w = console.screen_width() as u32;
    let h = console.screen_height() as u32;
    let rom_name = config
        .rom_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ROM");
    let title = format!("{} - {}", console.console_name(), rom_name);

    let mut window_builder = video.window(&title, w * config.scale, h * config.scale);
    window_builder.position_centered().resizable();
    if config.fullscreen {
        window_builder.fullscreen_desktop();
    }
    let window = window_builder.build().map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .accelerated()
        .build()
        .map_err(|e| e.to_string())?;

    let audio_queue: Option<AudioQueue<i16>> = if !config.no_audio {
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let desired = AudioSpecDesired {
            freq: Some(44_100),
            channels: Some(2),
            samples: Some(1024),
        };
        let q = audio
            .open_queue::<i16, _>(None, &desired)
            .map_err(|e| e.to_string())?;
        q.resume();
        Some(q)
    } else {
        None
    };

    let gc_sub = sdl.game_controller().ok();
    let mut controllers = open_controllers(gc_sub.as_ref());
    let mut input_config = InputConfig::load();
    let mut settings = AppSettings::load();
    let mut event_pump = sdl.event_pump().map_err(|e| e.to_string())?;
    let mut is_fullscreen = config.fullscreen;

    let _ = run_session(
        console,
        &config.rom_path,
        &mut canvas,
        &mut event_pump,
        audio_queue.as_ref(),
        gc_sub.as_ref(),
        &mut controllers,
        &mut input_config,
        &mut settings,
        &mut is_fullscreen,
        false,
    )?;
    Ok(())
}

pub fn open_controllers(gc_sub: Option<&sdl2::GameControllerSubsystem>) -> Vec<GameController> {
    let mut controllers = Vec::new();
    if let Some(gc) = gc_sub {
        if let Ok(n) = gc.num_joysticks() {
            for i in 0..n {
                if gc.is_game_controller(i) {
                    if let Ok(c) = gc.open(i) {
                        controllers.push(c);
                    }
                }
            }
        }
    }
    controllers
}

pub fn refresh_controllers(
    gc_sub: Option<&sdl2::GameControllerSubsystem>,
    controllers: &mut Vec<GameController>,
) {
    *controllers = open_controllers(gc_sub);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PauseItem {
    Resume,
    SaveSlot,
    SaveState,
    LoadState,
    AspectMode,
    Scanlines,
    Volume,
    FastForwardSpeed,
    Reset,
    SwapFaceButtons,
    ReturnToMenu,
    Quit,
}

impl PauseItem {
    fn label(&self, current_slot: usize, rom_path: &Path, settings: &AppSettings) -> String {
        match self {
            PauseItem::Resume => "RESUME".to_string(),
            PauseItem::SaveSlot => {
                let tag = if savestate::slot_exists(rom_path, current_slot) {
                    "USED"
                } else {
                    "EMPTY"
                };
                format!("SLOT: < {current_slot} > [{tag}]")
            }
            PauseItem::SaveState => format!("SAVE SLOT {current_slot} (F5)"),
            PauseItem::LoadState => format!("LOAD SLOT {current_slot} (F7)"),
            PauseItem::AspectMode => format!("ASPECT: {} (F2)", settings.aspect_mode.label()),
            PauseItem::Scanlines => format!(
                "SCANLINES: {} (F3)",
                if settings.scanlines { "ON" } else { "OFF" }
            ),
            PauseItem::Volume => {
                if settings.muted {
                    "VOLUME: MUTED (M)".to_string()
                } else {
                    format!("VOLUME: < {}% >", settings.volume)
                }
            }
            PauseItem::FastForwardSpeed => {
                if settings.ff_speed == 0 {
                    "FF SPEED: MAX".to_string()
                } else {
                    format!("FF SPEED: {}X", settings.ff_speed)
                }
            }
            PauseItem::Reset => "RESET (F1)".to_string(),
            PauseItem::SwapFaceButtons => "SWAP GP A/B".to_string(),
            PauseItem::ReturnToMenu => "HOME MENU".to_string(),
            PauseItem::Quit => "QUIT".to_string(),
        }
    }
}

struct OsdToast {
    message: String,
    expires_at: Instant,
}

fn apply_aspect_mode(
    canvas: &mut Canvas<Window>,
    w: u32,
    h: u32,
    mode: AspectMode,
) -> Result<(), String> {
    match mode {
        AspectMode::Native => {
            canvas.set_integer_scale(false).map_err(|e| e.to_string())?;
            canvas.set_logical_size(w, h).map_err(|e| e.to_string())?;
        }
        AspectMode::FourThree => {
            canvas.set_integer_scale(false).map_err(|e| e.to_string())?;
            let target_w = (h * 4 + 1) / 3;
            canvas
                .set_logical_size(target_w, h)
                .map_err(|e| e.to_string())?;
        }
        AspectMode::Integer => {
            canvas.set_logical_size(w, h).map_err(|e| e.to_string())?;
            canvas.set_integer_scale(true).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn run_session<C: Console>(
    mut console: C,
    rom_path: &Path,
    canvas: &mut Canvas<Window>,
    event_pump: &mut EventPump,
    audio_queue: Option<&AudioQueue<i16>>,
    gc_sub: Option<&sdl2::GameControllerSubsystem>,
    controllers: &mut Vec<GameController>,
    input_config: &mut InputConfig,
    settings: &mut AppSettings,
    is_fullscreen: &mut bool,
    allow_menu: bool,
) -> Result<ExitAction, String> {
    let sram_path = rom_path.with_extension("sav");

    if sram_path.exists() {
        if let Ok(data) = fs::read(&sram_path) {
            if let Err(e) = console.load_sram(&data) {
                eprintln!("Warning: failed to load SRAM from {}: {e}", sram_path.display());
            }
        }
    }

    let w = console.screen_width() as u32;
    let h = console.screen_height() as u32;
    let rom_name = rom_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ROM");
    let _ = canvas
        .window_mut()
        .set_title(&format!("{} - {}", console.console_name(), rom_name));
    apply_aspect_mode(canvas, w, h, settings.aspect_mode)?;

    let texture_creator = canvas.texture_creator();
    let mut texture = texture_creator
        .create_texture_streaming(PixelFormatEnum::ARGB8888, w, h * 2)
        .map_err(|e| e.to_string())?;

    if let Some(q) = audio_queue {
        q.clear();
        let prefill = vec![0i16; 4410]; // ~50 ms stereo silence pre-buffer
        let _ = q.queue_audio(&prefill);
        q.resume();
    }

    let mut keys_down: HashSet<Keycode> = HashSet::new();
    let mut audio_buf: Vec<i16> = Vec::with_capacity(4096);
    let mut overlay_fb = vec![0u32; (w * h) as usize];
    let frame_duration = Duration::from_secs_f64(1.0 / console.target_fps());
    let mut next_frame = Instant::now();
    let mut paused = false;
    let mut menu_open = false;
    let mut menu_selected = 0usize;
    let mut current_slot = 0usize;
    let mut rewind = RewindBuffer::new(120, 15);
    let mut frame_counter: u32 = 0;
    let mut last_rewind_step = Instant::now();
    let mut last_ff_present = Instant::now();
    let mut toast: Option<OsdToast> = None;

    let menu_items: Vec<PauseItem> = if allow_menu {
        vec![
            PauseItem::Resume,
            PauseItem::SaveSlot,
            PauseItem::SaveState,
            PauseItem::LoadState,
            PauseItem::AspectMode,
            PauseItem::Scanlines,
            PauseItem::Volume,
            PauseItem::FastForwardSpeed,
            PauseItem::Reset,
            PauseItem::SwapFaceButtons,
            PauseItem::ReturnToMenu,
            PauseItem::Quit,
        ]
    } else {
        vec![
            PauseItem::Resume,
            PauseItem::SaveSlot,
            PauseItem::SaveState,
            PauseItem::LoadState,
            PauseItem::AspectMode,
            PauseItem::Scanlines,
            PauseItem::Volume,
            PauseItem::FastForwardSpeed,
            PauseItem::Reset,
            PauseItem::SwapFaceButtons,
            PauseItem::Quit,
        ]
    };

    let show_toast = |toast: &mut Option<OsdToast>, msg: &str| {
        *toast = Some(OsdToast {
            message: msg.to_string(),
            expires_at: Instant::now() + Duration::from_millis(1600),
        });
    };

    let exit_action = 'main: loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => break 'main ExitAction::Quit,
                Event::ControllerDeviceAdded { .. } => {
                    refresh_controllers(gc_sub, controllers);
                    show_toast(&mut toast, "CONTROLLER CONNECTED");
                }
                Event::ControllerDeviceRemoved { .. } => {
                    refresh_controllers(gc_sub, controllers);
                    show_toast(&mut toast, "CONTROLLER REMOVED");
                }
                Event::KeyDown {
                    keycode: Some(k),
                    repeat: false,
                    ..
                } => match k {
                    Keycode::F10 => {
                        break 'main if allow_menu {
                            ExitAction::ReturnToMenu
                        } else {
                            ExitAction::Quit
                        };
                    }
                    Keycode::Escape => {
                        menu_open = !menu_open;
                        paused = menu_open;
                        menu_selected = 0;
                        keys_down.clear();
                        if let Some(q) = audio_queue {
                            if paused {
                                q.pause();
                            } else {
                                q.resume();
                            }
                        }
                        next_frame = Instant::now();
                    }
                    Keycode::Up if menu_open => {
                        menu_selected = if menu_selected == 0 {
                            menu_items.len() - 1
                        } else {
                            menu_selected - 1
                        };
                    }
                    Keycode::Down if menu_open => {
                        menu_selected = (menu_selected + 1) % menu_items.len();
                    }
                    Keycode::Left if menu_open => match menu_items[menu_selected] {
                        PauseItem::SaveSlot => {
                            current_slot =
                                (current_slot + savestate::NUM_SLOTS - 1) % savestate::NUM_SLOTS;
                        }
                        PauseItem::Volume => {
                            settings.muted = false;
                            settings.volume = settings.volume.saturating_sub(10);
                            let _ = settings.save();
                        }
                        PauseItem::FastForwardSpeed => {
                            settings.ff_speed = match settings.ff_speed {
                                2 => 0,
                                3 => 2,
                                4 => 3,
                                _ => 4,
                            };
                            let _ = settings.save();
                        }
                        _ => {}
                    },
                    Keycode::Right if menu_open => match menu_items[menu_selected] {
                        PauseItem::SaveSlot => {
                            current_slot = (current_slot + 1) % savestate::NUM_SLOTS;
                        }
                        PauseItem::Volume => {
                            settings.muted = false;
                            settings.volume = (settings.volume + 10).min(100);
                            let _ = settings.save();
                        }
                        PauseItem::FastForwardSpeed => {
                            settings.ff_speed = match settings.ff_speed {
                                2 => 3,
                                3 => 4,
                                4 => 0,
                                _ => 2,
                            };
                            let _ = settings.save();
                        }
                        _ => {}
                    },
                    Keycode::Return | Keycode::X | Keycode::Z if menu_open => {
                        match menu_items[menu_selected] {
                            PauseItem::Resume => {
                                menu_open = false;
                                paused = false;
                                if let Some(q) = audio_queue {
                                    q.resume();
                                }
                                next_frame = Instant::now();
                            }
                            PauseItem::SaveSlot => {
                                current_slot = (current_slot + 1) % savestate::NUM_SLOTS;
                            }
                            PauseItem::SaveState => {
                                match savestate::save_to_slot(&console, rom_path, current_slot) {
                                    Ok(()) => show_toast(&mut toast, &format!("SAVED SLOT {current_slot}")),
                                    Err(_) => show_toast(&mut toast, "SAVE FAILED"),
                                }
                                menu_open = false;
                                paused = false;
                                if let Some(q) = audio_queue {
                                    q.resume();
                                }
                                next_frame = Instant::now();
                            }
                            PauseItem::LoadState => {
                                match savestate::load_from_slot(&mut console, rom_path, current_slot) {
                                    Ok(()) => {
                                        if let Some(q) = audio_queue {
                                            q.clear();
                                            let prefill = vec![0i16; 4410];
                                            let _ = q.queue_audio(&prefill);
                                        }
                                        show_toast(&mut toast, &format!("LOADED SLOT {current_slot}"));
                                    }
                                    Err(_) => show_toast(&mut toast, &format!("SLOT {current_slot} EMPTY")),
                                }
                                menu_open = false;
                                paused = false;
                                if let Some(q) = audio_queue {
                                    q.resume();
                                }
                                next_frame = Instant::now();
                            }
                            PauseItem::AspectMode => {
                                settings.aspect_mode = settings.aspect_mode.next();
                                let _ = apply_aspect_mode(canvas, w, h, settings.aspect_mode);
                                let _ = settings.save();
                                show_toast(&mut toast, &format!("ASPECT: {}", settings.aspect_mode.label()));
                            }
                            PauseItem::Scanlines => {
                                settings.scanlines = !settings.scanlines;
                                let _ = settings.save();
                                show_toast(
                                    &mut toast,
                                    if settings.scanlines {
                                        "SCANLINES: ON"
                                    } else {
                                        "SCANLINES: OFF"
                                    },
                                );
                            }
                            PauseItem::Volume => {
                                settings.muted = !settings.muted;
                                let _ = settings.save();
                                show_toast(
                                    &mut toast,
                                    if settings.muted {
                                        "AUDIO MUTED"
                                    } else {
                                        "AUDIO UNMUTED"
                                    },
                                );
                            }
                            PauseItem::FastForwardSpeed => {
                                settings.ff_speed = match settings.ff_speed {
                                    2 => 3,
                                    3 => 4,
                                    4 => 0,
                                    _ => 2,
                                };
                                let _ = settings.save();
                            }
                            PauseItem::Reset => {
                                console.reset();
                                if let Some(q) = audio_queue {
                                    q.clear();
                                    let prefill = vec![0i16; 4410];
                                    let _ = q.queue_audio(&prefill);
                                    q.resume();
                                }
                                show_toast(&mut toast, "CONSOLE RESET");
                                menu_open = false;
                                paused = false;
                                next_frame = Instant::now();
                            }
                            PauseItem::SwapFaceButtons => {
                                input_config.players[0].swap_gamepad_face_buttons();
                                let _ = input_config.save();
                                show_toast(&mut toast, "SWAPPED P1 A/B & X/Y");
                            }
                            PauseItem::ReturnToMenu => break 'main ExitAction::ReturnToMenu,
                            PauseItem::Quit => break 'main ExitAction::Quit,
                        }
                    }
                    Keycode::Space if !menu_open => {
                        paused = !paused;
                        if let Some(q) = audio_queue {
                            if paused {
                                q.pause();
                            } else {
                                q.resume();
                            }
                        }
                        show_toast(&mut toast, if paused { "PAUSED" } else { "RESUMED" });
                        next_frame = Instant::now();
                    }
                    Keycode::M if !menu_open && !input_config.is_key_bound(Keycode::M) => {
                        settings.muted = !settings.muted;
                        let _ = settings.save();
                        if settings.muted {
                            if let Some(q) = audio_queue {
                                q.clear();
                            }
                            show_toast(&mut toast, "MUTED");
                        } else {
                            show_toast(&mut toast, &format!("VOLUME: {}%", settings.volume));
                        }
                    }
                    Keycode::F1 => {
                        console.reset();
                        if let Some(q) = audio_queue {
                            q.clear();
                            let prefill = vec![0i16; 4410];
                            let _ = q.queue_audio(&prefill);
                        }
                        show_toast(&mut toast, "CONSOLE RESET");
                    }
                    Keycode::F2 => {
                        settings.aspect_mode = settings.aspect_mode.next();
                        let _ = apply_aspect_mode(canvas, w, h, settings.aspect_mode);
                        let _ = settings.save();
                        show_toast(&mut toast, &format!("ASPECT: {}", settings.aspect_mode.label()));
                    }
                    Keycode::F3 => {
                        settings.scanlines = !settings.scanlines;
                        let _ = settings.save();
                        show_toast(
                            &mut toast,
                            if settings.scanlines {
                                "SCANLINES: ON"
                            } else {
                                "SCANLINES: OFF"
                            },
                        );
                    }
                    Keycode::F5 => match savestate::save_to_slot(&console, rom_path, current_slot) {
                        Ok(()) => show_toast(&mut toast, &format!("SAVED SLOT {current_slot}")),
                        Err(e) => {
                            eprintln!("Save state error: {e}");
                            show_toast(&mut toast, "SAVE STATE ERROR");
                        }
                    },
                    Keycode::F6 => {
                        current_slot = (current_slot + 1) % savestate::NUM_SLOTS;
                        let tag = if savestate::slot_exists(rom_path, current_slot) {
                            "USED"
                        } else {
                            "EMPTY"
                        };
                        show_toast(&mut toast, &format!("SLOT {current_slot} ({tag})"));
                    }
                    Keycode::F7 => match savestate::load_from_slot(&mut console, rom_path, current_slot) {
                        Ok(()) => {
                            if let Some(q) = audio_queue {
                                q.clear();
                                let prefill = vec![0i16; 4410];
                                let _ = q.queue_audio(&prefill);
                            }
                            show_toast(&mut toast, &format!("LOADED SLOT {current_slot}"));
                        }
                        Err(_) => {
                            show_toast(&mut toast, &format!("SLOT {current_slot} EMPTY"));
                        }
                    },
                    Keycode::F8 => {
                        current_slot = (current_slot + savestate::NUM_SLOTS - 1) % savestate::NUM_SLOTS;
                        let tag = if savestate::slot_exists(rom_path, current_slot) {
                            "USED"
                        } else {
                            "EMPTY"
                        };
                        show_toast(&mut toast, &format!("SLOT {current_slot} ({tag})"));
                    }
                    Keycode::F11 => {
                        *is_fullscreen = !*is_fullscreen;
                        let mode = if *is_fullscreen {
                            sdl2::video::FullscreenType::Desktop
                        } else {
                            sdl2::video::FullscreenType::Off
                        };
                        let _ = canvas.window_mut().set_fullscreen(mode);
                    }
                    _ => {
                        if !menu_open {
                            keys_down.insert(k);
                        }
                    }
                },
                Event::KeyUp {
                    keycode: Some(k), ..
                } => {
                    keys_down.remove(&k);
                }
                Event::ControllerButtonDown { button, .. } if menu_open => match button {
                    Button::DPadUp => {
                        menu_selected = if menu_selected == 0 {
                            menu_items.len() - 1
                        } else {
                            menu_selected - 1
                        };
                    }
                    Button::DPadDown => {
                        menu_selected = (menu_selected + 1) % menu_items.len();
                    }
                    Button::B | Button::Start => {
                        menu_open = false;
                        paused = false;
                        if let Some(q) = audio_queue {
                            q.resume();
                        }
                        next_frame = Instant::now();
                    }
                    Button::A => {
                        if menu_items[menu_selected] == PauseItem::Resume {
                            menu_open = false;
                            paused = false;
                            if let Some(q) = audio_queue {
                                q.resume();
                            }
                            next_frame = Instant::now();
                        } else if menu_items[menu_selected] == PauseItem::ReturnToMenu {
                            break 'main ExitAction::ReturnToMenu;
                        } else if menu_items[menu_selected] == PauseItem::Quit {
                            break 'main ExitAction::Quit;
                        }
                    }
                    _ => {}
                },
                Event::Window {
                    win_event: sdl2::event::WindowEvent::FocusLost,
                    ..
                } => {
                    keys_down.clear();
                }
                _ => {}
            }
        }

        if !menu_open {
            let p1 = input_config.players[0].sample(&keys_down, controllers, 0);
            let p2 = input_config.players[1].sample(&keys_down, controllers, 1);
            console.set_controller(0, p1);
            console.set_controller(1, p2);
        } else {
            console.set_controller(0, Default::default());
            console.set_controller(1, Default::default());
        }

        let rewinding = !menu_open
            && !paused
            && keys_down.contains(&Keycode::R)
            && !input_config.is_key_bound(Keycode::R);
        let fast_forward = !menu_open && !rewinding && keys_down.contains(&Keycode::Tab);

        if let Some(ref t) = toast {
            if Instant::now() >= t.expires_at {
                toast = None;
            }
        }

        if !paused {
            if rewinding {
                if last_rewind_step.elapsed() >= Duration::from_millis(75) {
                    if let Some(snap) = rewind.pop() {
                        let _ = console.load_state(&snap);
                        if let Some(q) = audio_queue {
                            q.clear();
                        }
                        show_toast(&mut toast, "REWINDING <<");
                    } else {
                        show_toast(&mut toast, "REWIND: START");
                    }
                    last_rewind_step = Instant::now();
                }
            } else {
                if rewind.should_capture(frame_counter) {
                    if let Ok(snap) = console.save_state() {
                        rewind.push(snap);
                    }
                }
                frame_counter = frame_counter.wrapping_add(1);
                console.step_frame();

                audio_buf.clear();
                console.drain_audio_samples(&mut audio_buf);
                if let Some(q) = audio_queue {
                    if !fast_forward {
                        scale_audio_samples(&mut audio_buf, settings.volume, settings.muted);
                        let _ = q.queue_audio(&audio_buf);
                    }
                }
            }
        }

        let present_this_frame =
            paused || !fast_forward || last_ff_present.elapsed() >= Duration::from_millis(16);
        if present_this_frame {
            let fb = console.frame_buffer();
            let has_overlay = menu_open || toast.is_some();
            let src_fb: &[u32] = if has_overlay {
                overlay_fb.copy_from_slice(fb);
                if menu_open {
                    draw_pause_menu(
                        &mut overlay_fb,
                        w as usize,
                        h as usize,
                        &menu_items,
                        menu_selected,
                        current_slot,
                        rom_path,
                        settings,
                    );
                }
                if let Some(ref t) = toast {
                    draw_toast(&mut overlay_fb, w as usize, h as usize, &t.message);
                }
                &overlay_fb
            } else {
                fb
            };

            let use_scanlines = settings.scanlines;
            texture
                .with_lock(None, |dst: &mut [u8], pitch: usize| {
                    let row_bytes = w as usize * 4;
                    for y in 0..h as usize {
                        let src_row = &src_fb[y * w as usize..(y + 1) * w as usize];
                        let src_bytes = unsafe {
                            std::slice::from_raw_parts(src_row.as_ptr() as *const u8, row_bytes)
                        };
                        let dst_even = &mut dst[(y * 2) * pitch..(y * 2) * pitch + row_bytes];
                        dst_even.copy_from_slice(src_bytes);

                        let dst_odd = &mut dst[(y * 2 + 1) * pitch..(y * 2 + 1) * pitch + row_bytes];
                        if !use_scanlines {
                            dst_odd.copy_from_slice(src_bytes);
                        } else {
                            let dst_u32 = unsafe {
                                std::slice::from_raw_parts_mut(
                                    dst_odd.as_mut_ptr() as *mut u32,
                                    w as usize,
                                )
                            };
                            for (d, &px) in dst_u32.iter_mut().zip(src_row.iter()) {
                                *d = ((px >> 1) & 0x007F_7F7F) + ((px >> 3) & 0x001F_1F1F);
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            last_ff_present = Instant::now();
            canvas.clear();
            let _ = canvas.copy(&texture, None, None);
            canvas.present();
        }

        if paused || rewinding {
            std::thread::sleep(Duration::from_millis(16));
            next_frame = Instant::now();
        } else if fast_forward {
            if settings.ff_speed > 0 {
                next_frame += frame_duration / settings.ff_speed as u32;
                let now = Instant::now();
                if next_frame > now {
                    std::thread::sleep(next_frame - now);
                } else if now - next_frame > frame_duration * 2 {
                    next_frame = now;
                }
            } else {
                next_frame = Instant::now();
            }
        } else if let Some(q) = audio_queue {
            let target_water = (44_100 * 2 * 2 * 50 / 1000) as u32; // ~50 ms
            let mut waited = 0;
            while q.size() > target_water && waited < 40 {
                std::thread::sleep(Duration::from_millis(1));
                waited += 1;
            }
            next_frame = Instant::now();
        } else {
            next_frame += frame_duration;
            let now = Instant::now();
            if next_frame > now {
                std::thread::sleep(next_frame - now);
            } else if now - next_frame > frame_duration * 4 {
                next_frame = now;
            }
        }
    };

    if let Some(q) = audio_queue {
        q.clear();
    }
    save_sram_if_present(&console, &sram_path);
    Ok(exit_action)
}

fn draw_toast(fb: &mut [u32], w: usize, h: usize, msg: &str) {
    let tw = draw::text_width(msg, 1);
    let bw = (tw + 14).min(w as i32 - 8);
    let bx = (w as i32 - bw) / 2;
    let by = 8;
    draw::blend_rect(fb, w, h, bx, by, bw, 15, 0x0F172A, 210);
    draw::draw_border(fb, w, h, bx, by, bw, 15, 0x3B82F6);
    draw::draw_text_centered(fb, w, h, w as i32 / 2, by + 4, msg, 1, 0xF8FAFC);
}

fn draw_pause_menu(
    fb: &mut [u32],
    w: usize,
    h: usize,
    items: &[PauseItem],
    selected: usize,
    current_slot: usize,
    rom_path: &Path,
    settings: &AppSettings,
) {
    draw::blend_rect(fb, w, h, 0, 0, w as i32, h as i32, 0x090D16, 175);
    let box_w = 180;
    let item_h = 15;
    let box_h = 28 + (items.len() as i32) * item_h + 10;
    let bx = (w as i32 - box_w) / 2;
    let by = (h as i32 - box_h) / 2;

    draw::fill_rect(fb, w, h, bx, by, box_w, box_h, 0x141A24);
    draw::draw_border(fb, w, h, bx, by, box_w, box_h, 0x3B82F6);
    draw::fill_rect(fb, w, h, bx + 1, by + 1, box_w - 2, 20, 0x1E293B);
    draw::draw_text_centered(fb, w, h, w as i32 / 2, by + 7, "PAUSED", 1, 0xF1F5F9);

    for (i, item) in items.iter().enumerate() {
        let iy = by + 26 + (i as i32) * item_h;
        let is_sel = i == selected;
        if is_sel {
            draw::fill_rect(fb, w, h, bx + 8, iy, box_w - 16, 13, 0x2563EB);
        }
        let col = if is_sel { 0xFFFFFF } else { 0xCBD5E1 };
        let lbl = item.label(current_slot, rom_path, settings);
        draw::draw_text_centered(fb, w, h, w as i32 / 2, iy + 3, &lbl, 1, col);
    }
}

pub fn scale_audio_samples(buf: &mut [i16], volume: u8, muted: bool) {
    if muted || volume == 0 {
        buf.fill(0);
        return;
    }
    if volume >= 100 {
        return;
    }
    let vol = volume as i32;
    for s in buf.iter_mut() {
        *s = ((*s as i32 * vol) / 100) as i16;
    }
}

fn save_sram_if_present<C: Console>(console: &C, path: &Path) {
    if let Some(sram) = console.sram() {
        if !sram.is_empty() {
            if let Err(e) = fs::write(path, sram) {
                eprintln!("Warning: failed to save SRAM to {}: {e}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::scale_audio_samples;

    #[test]
    fn audio_scaling_and_mute() {
        let mut samples = [1000i16, -2000, 500];
        scale_audio_samples(&mut samples, 50, false);
        assert_eq!(samples, [500, -1000, 250]);

        scale_audio_samples(&mut samples, 80, true);
        assert_eq!(samples, [0, 0, 0]);
    }
}

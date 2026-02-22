use std::{collections::HashMap, error::Error, fmt, io};

use config::{Config, ConfigError, Environment, File};
use crossterm::terminal;
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
    crossterm::{
        event::{
            self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
            KeyModifiers,
        },
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
};
use serde::Deserialize;
use serde::de::{self, Deserializer, SeqAccess, Visitor};

mod app;
mod ui;
use crate::{
    app::{App, CurrentScreen, CurrentlyEditing},
    ui::ui,
};

#[derive(Eq, Hash, PartialEq, Debug)]
pub struct KeyBind(Vec<KeyEvent>);

pub struct KeyBindVisitor;

impl<'de> Visitor<'de> for KeyBindVisitor {
    // The type that our Visitor is going to produce.
    type Value = KeyBind;

    // Format a message stating what data this Visitor expects to receive.
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a keybind")
    }

    fn visit_string<E>(self, v: String) -> Result<KeyBind, E>
    where
        E: de::Error,
    {
        let mut keybind = Vec::<KeyEvent>::new();
        let inside_mod = false;
        for c in v.chars() {
            if inside_mod {
                continue;
            } else {
                keybind.push(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
            }
        }
        Ok(KeyBind(keybind))
        // Ok(KeyBind(vec![KeyEvent::new(
        //     KeyCode::Char('a'),
        //     KeyModifiers::NONE,
        // )]))
    }
}

impl<'de> Deserialize<'de> for KeyBind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_string(KeyBindVisitor {})
    }
}

#[derive(Debug, Hash, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Up,
    Down,
    GoBack,
    Enter,
    New,
    Delete,
}

#[derive(Debug)]
pub enum KeyOrAction {
    Key(Box<KeyOrAction>),
    Action(Action),
}

#[derive(Deserialize, Debug)]
pub struct Settings {
    #[serde(rename = "keymap")]
    keymap_raw: HashMap<Action, Vec<KeyBind>>,
    #[serde(skip)]
    keymap: HashMap<KeyEvent, KeyOrAction>,
}

fn load_settings() -> Result<Settings, ConfigError> {
    let settings: Settings = Config::builder()
        .add_source(File::with_name("config"))
        .add_source(Environment::with_prefix("APP").separator("__")) // TODO: change APP
        .build()?
        .try_deserialize()?;

    for (action, keybinds) in settings.keymap_raw.iter() {
        // TODO: fill keymap: HashMap<KeyEvent, KeyOrAction>,
        println!("{:?} = {:?}", action, keybinds)
    }
    Ok(settings)
}

fn main() -> Result<(), Box<dyn Error>> {
    let settings = load_settings()?;

    // setup terminal
    enable_raw_mode()?;
    let mut stderr = io::stderr(); // To output errors through stderr, and output through stdout
    execute!(stderr, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stderr);
    let mut terminal = Terminal::new(backend)?;
    terminal::Clear(terminal::ClearType::All);

    // create app and run it
    let mut app = App::new();
    let res = run_app(&mut terminal, &mut app);

    // restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    // if let Ok(do_print) = res {
    //     if do_print {
    //         app.print_json()?;
    //     }
    // } else if let Err(err) = res {
    //     println!("{err:?}");
    // }

    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<bool>
where
    std::io::Error: From<<B as Backend>::Error>,
{
    loop {
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == event::KeyEventKind::Release {
                // Skip events that are not KeyEventKind::Press
                continue;
            }
            println!("pressed {:?}", key);
            match app.current_screen {
                CurrentScreen::Main => match key.code {
                    KeyCode::Char('e') => {
                        app.current_screen = CurrentScreen::Editing;
                        app.currently_editing = Some(CurrentlyEditing::Key);
                    }
                    KeyCode::Char('q') => {
                        // app.current_screen = CurrentScreen::Exiting;
                        return Ok(true);
                    }
                    _ => {}
                },
                // CurrentScreen::Exiting => match key.code {
                //     KeyCode::Char('y') => {
                //         return Ok(true);
                //     }
                //     KeyCode::Char('n') | KeyCode::Char('q') => {
                //         return Ok(false);
                //     }
                //     _ => {}
                // },
                CurrentScreen::Editing if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Enter => {
                        if let Some(editing) = &app.currently_editing {
                            match editing {
                                CurrentlyEditing::Key => {
                                    app.currently_editing = Some(CurrentlyEditing::Value);
                                }
                                CurrentlyEditing::Value => {
                                    app.save_key_value();
                                    app.current_screen = CurrentScreen::Main;
                                }
                            }
                        }
                    }
                    KeyCode::Backspace => {
                        if let Some(editing) = &app.currently_editing {
                            match editing {
                                CurrentlyEditing::Key => {
                                    app.key_input.pop();
                                }
                                CurrentlyEditing::Value => {
                                    app.value_input.pop();
                                }
                            }
                        }
                    }
                    KeyCode::Esc => {
                        app.current_screen = CurrentScreen::Main;
                        app.currently_editing = None;
                    }
                    KeyCode::Tab => {
                        app.toggle_editing();
                    }
                    KeyCode::Char(value) => {
                        if let Some(editing) = &app.currently_editing {
                            match editing {
                                CurrentlyEditing::Key => {
                                    app.key_input.push(value);
                                }
                                CurrentlyEditing::Value => {
                                    app.value_input.push(value);
                                }
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
}

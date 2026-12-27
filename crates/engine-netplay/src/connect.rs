//! The Multiplayer screen before a room exists: host one on a chosen port,
//! or join one by address, room code and name.
//!
//! The menu is a model with no sockets: a host steps it with the pad and
//! typed text and acts on the [`ConnectAction`] it returns (the native
//! window opens a relay or a connection; a browser page, which cannot
//! listen, offers only the join half). It draws through the same room
//! screen composition as a room ([`crate::screens`]).

use legaia_engine_system::pad::PadButton;
use legaia_engine_ui::expansion_modes::netplay::NetMenuRow;
use legaia_engine_ui::prompt_words::{ARROWS, prompt_words};
use legaia_netplay::DEFAULT_PORT;
use legaia_netplay::protocol::{MAX_NAME_LEN, ROOM_CODE_ALPHABET, RoomCode};

/// A typed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Port,
    Address,
    Room,
    Name,
}

/// Characters of a value a row holds beside its label.
const VALUE_CHARS: usize = 14;

/// The menu's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    HostPort,
    Host,
    Address,
    Room,
    Name,
    Join,
    Close,
}

/// What a step asks of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectAction {
    Host {
        port: u16,
        name: String,
    },
    Join {
        addr: String,
        room: RoomCode,
        name: String,
    },
    Close,
}

/// The Multiplayer screen's state.
#[derive(Debug, Clone)]
pub struct ConnectMenu {
    /// This host can listen (the native window; not a browser page).
    pub can_host: bool,
    pub port: u16,
    pub address: String,
    pub room: String,
    pub name: String,
    cursor: usize,
    /// The field being typed into, and its text so far.
    pub editing: Option<(Field, String)>,
    /// Why the last attempt failed.
    pub notice: Option<String>,
    /// The release this program ships in, shown under the hints, for a
    /// host that has one to name (the native window's
    /// `legaia_release_version::VERSION`). Players compare it before a
    /// join; a browser page leaves it `None`.
    pub release: Option<String>,
}

impl ConnectMenu {
    pub fn new(can_host: bool, name: &str) -> Self {
        Self {
            can_host,
            port: DEFAULT_PORT,
            address: String::new(),
            room: String::new(),
            name: name.to_string(),
            // A host that can host opens on "Host a room", the port over it
            // being a detail most rooms leave alone.
            cursor: usize::from(can_host),
            editing: None,
            notice: None,
            release: None,
        }
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.can_host {
            rows.extend([Row::HostPort, Row::Host]);
        }
        rows.extend([Row::Address, Row::Room, Row::Name, Row::Join, Row::Close]);
        rows
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// One frame of pad edges. While a field is being typed the host routes
    /// the keyboard to [`Self::type_text`], so these edges are a
    /// controller's, and it types with them ([`Self::pad_type`]).
    pub fn step(&mut self, pressed: u16) -> Option<ConnectAction> {
        let hit = |b: PadButton| pressed & b.mask() != 0;
        if self.editing.is_some() {
            if hit(PadButton::Cross) || hit(PadButton::Start) {
                self.commit();
            } else if hit(PadButton::Circle) {
                self.cancel_edit();
            } else if hit(PadButton::Left) {
                self.backspace();
            } else if hit(PadButton::Right) {
                self.pad_type(0);
            } else if hit(PadButton::Up) {
                self.pad_type(1);
            } else if hit(PadButton::Down) {
                self.pad_type(-1);
            }
            return None;
        }
        self.notice = self.notice.take().filter(|_| pressed == 0);
        let rows = self.rows();
        self.cursor = self.cursor.min(rows.len() - 1);
        if hit(PadButton::Circle) || hit(PadButton::Triangle) {
            return Some(ConnectAction::Close);
        }
        if hit(PadButton::Up) {
            self.cursor = (self.cursor + rows.len() - 1) % rows.len();
        }
        if hit(PadButton::Down) {
            self.cursor = (self.cursor + 1) % rows.len();
        }
        let row = rows[self.cursor];
        if row == Row::HostPort {
            if hit(PadButton::Left) {
                self.port = self.port.saturating_sub(1).max(1);
            }
            if hit(PadButton::Right) {
                self.port = self.port.saturating_add(1);
            }
        }
        if !hit(PadButton::Cross) {
            return None;
        }
        let edit = |f: Field, v: &str| Some((f, v.to_string()));
        match row {
            Row::HostPort => self.editing = edit(Field::Port, &self.port.to_string()),
            Row::Address => self.editing = edit(Field::Address, &self.address),
            Row::Room => self.editing = edit(Field::Room, &self.room),
            Row::Name => self.editing = edit(Field::Name, &self.name),
            Row::Host => {
                return Some(ConnectAction::Host {
                    port: self.port,
                    name: self.player_name(),
                });
            }
            Row::Join => return self.join(),
            Row::Close => return Some(ConnectAction::Close),
        }
        None
    }

    fn player_name(&self) -> String {
        match self.name.trim() {
            "" => "Player".to_string(),
            n => n.to_string(),
        }
    }

    fn join(&mut self) -> Option<ConnectAction> {
        if self.address.trim().is_empty() {
            self.notice = Some("Type the host's address in Address first".into());
            return None;
        }
        let Some(room) = RoomCode::parse(&self.room) else {
            self.notice = Some("Type the host's six-character code in Room code".into());
            return None;
        };
        let addr = match self.address.trim() {
            a if a.contains(':') => a.to_string(),
            a => format!("{a}:{DEFAULT_PORT}"),
        };
        Some(ConnectAction::Join {
            addr,
            room,
            name: self.player_name(),
        })
    }

    /// Typing with a controller: `0` adds a character, `1` and `-1` change
    /// the last one to the next or the previous the field takes.
    fn pad_type(&mut self, dir: i32) {
        let Some((field, v)) = self.editing.as_mut() else {
            return;
        };
        let set: Vec<char> = match field {
            Field::Port => "0123456789".chars().collect(),
            Field::Address => "0123456789.:-abcdefghijklmnopqrstuvwxyz".chars().collect(),
            Field::Room => ROOM_CODE_ALPHABET.iter().map(|&b| b as char).collect(),
            Field::Name => ('A'..='Z')
                .chain('a'..='z')
                .chain('0'..='9')
                .chain([' '])
                .collect(),
        };
        let last = if dir == 0 { None } else { v.pop() };
        let next = match last {
            None => set[0],
            Some(c) => {
                let at = set.iter().position(|&s| s == c).unwrap_or(0) as i32;
                set[(at + dir).rem_euclid(set.len() as i32) as usize]
            }
        };
        self.type_text(&next.to_string());
    }

    /// The footer while a field is typed, for the device used last.
    pub fn typing_keys(&self) -> &'static str {
        if prompt_words(ARROWS) == ARROWS {
            "Enter done  Esc cancel"
        } else {
            "Up/Down change  Right add  Left delete  Cross done"
        }
    }

    /// Typed characters into the field being edited.
    pub fn type_text(&mut self, text: &str) {
        let Some((field, value)) = self.editing.as_mut() else {
            return;
        };
        for c in text.chars().filter(|c| !c.is_control()) {
            let ok = match field {
                Field::Port => c.is_ascii_digit() && value.len() < 5,
                Field::Room => c.is_ascii_alphanumeric() && value.len() < 6,
                Field::Address => !c.is_whitespace() && value.len() < 64,
                Field::Name => value.len() + c.len_utf8() <= MAX_NAME_LEN,
            };
            if ok {
                value.push(if *field == Field::Room {
                    c.to_ascii_uppercase()
                } else {
                    c
                });
            }
        }
    }

    pub fn backspace(&mut self) {
        if let Some((_, v)) = self.editing.as_mut() {
            v.pop();
        }
    }

    /// Keep the typed value.
    pub fn commit(&mut self) {
        let Some((field, v)) = self.editing.take() else {
            return;
        };
        match field {
            Field::Port => match v.parse::<u16>() {
                Ok(p) if p > 0 => self.port = p,
                _ => self.notice = Some("Port not changed: use a number from 1 to 65535".into()),
            },
            Field::Address => self.address = v,
            Field::Room => self.room = v,
            Field::Name => self.name = v,
        }
    }

    /// Drop the typed value.
    pub fn cancel_edit(&mut self) {
        self.editing = None;
    }

    /// The menu as room-screen rows.
    pub fn menu_rows(&self) -> Vec<NetMenuRow> {
        let row = |label: &str, value: Option<String>| NetMenuRow {
            label: label.to_string(),
            value,
            enabled: true,
        };
        // The field being typed shows its text where it will stand. A long
        // value keeps its end, which is the part being typed.
        let show = |f: Field, v: &str| {
            let typed = self.editing.as_ref().filter(|(e, _)| *e == f);
            let v = match typed {
                Some((_, t)) => format!("{t}_"),
                None if v.is_empty() => "type...".to_string(),
                None => v.to_string(),
            };
            let n = v.chars().count();
            Some(if n > VALUE_CHARS {
                format!(
                    "..{}",
                    v.chars().skip(n + 2 - VALUE_CHARS).collect::<String>()
                )
            } else {
                v
            })
        };
        self.rows()
            .into_iter()
            .map(|r| match r {
                Row::HostPort => row("Host on port", show(Field::Port, &self.port.to_string())),
                Row::Host => row("Host a room", None),
                Row::Address => row("Address", show(Field::Address, &self.address)),
                Row::Room => row("Room code", show(Field::Room, &self.room)),
                Row::Name => row("Name", show(Field::Name, &self.name)),
                Row::Join => row("Join", None),
                Row::Close => row("Close", None),
            })
            .collect()
    }

    /// The hint lines the screen shows where a room shows its chat.
    pub fn hints(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.can_host {
            out.push("Host a room: then share its address and code.".to_string());
        }
        out.push("Join: type the host's address and code first.".to_string());
        out.push(prompt_words(
            "Cross starts typing in a field. Enter ends it.",
        ));
        if let Some(v) = &self.release {
            out.push(format!("Version {v}"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(m: &mut ConnectMenu, b: PadButton) -> Option<ConnectAction> {
        m.step(b.mask())
    }

    /// A player with a controller alone can fill every field in, and leave
    /// one again.
    #[test]
    fn a_controller_types_a_field() {
        let mut m = ConnectMenu::new(true, "");
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Cross);
        assert!(m.editing.is_some());
        press(&mut m, PadButton::Right);
        press(&mut m, PadButton::Up);
        press(&mut m, PadButton::Right);
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Cross);
        assert_eq!(m.address, "1z");
        press(&mut m, PadButton::Cross);
        press(&mut m, PadButton::Left);
        press(&mut m, PadButton::Circle);
        assert_eq!((m.address.as_str(), m.editing.is_none()), ("1z", true));
        // A full code keeps its six characters.
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Cross);
        for _ in 0..8 {
            press(&mut m, PadButton::Right);
        }
        press(&mut m, PadButton::Up);
        press(&mut m, PadButton::Start);
        assert!(RoomCode::parse(&m.room).is_some(), "{}", m.room);
    }

    #[test]
    fn a_long_value_keeps_its_end_and_a_typed_one_shows_in_its_row() {
        let mut m = ConnectMenu::new(false, "");
        m.address = "legaia.example.org:7462".into();
        let shown = |m: &ConnectMenu| m.menu_rows()[0].value.clone().unwrap();
        assert_eq!(shown(&m), "..ple.org:7462");
        press(&mut m, PadButton::Cross);
        m.type_text("1");
        assert_eq!(shown(&m), "..e.org:74621_");
    }

    /// A hint that wraps pushes the first one off the screen's five lines.
    #[test]
    fn every_hint_fits_one_line() {
        let mut m = ConnectMenu::new(true, "Noa");
        m.release = Some("1.29.0".to_string());
        for h in m.hints() {
            assert!(h.len() <= 48, "{h}");
        }
    }

    #[test]
    fn a_host_with_a_release_names_it_under_the_hints() {
        let mut m = ConnectMenu::new(false, "Noa");
        assert!(!m.hints().iter().any(|h| h.starts_with("Version")));
        m.release = Some("1.29.0".to_string());
        assert_eq!(m.hints().last().map(String::as_str), Some("Version 1.29.0"));
    }

    #[test]
    fn join_takes_the_typed_address_code_and_name() {
        let mut m = ConnectMenu::new(true, "Vahn");
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Cross);
        m.type_text("192.168.1.4");
        m.commit();
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Cross);
        m.type_text("k7qx2m!");
        m.commit();
        // Joining needs no name change; Down twice reaches Join.
        press(&mut m, PadButton::Down);
        press(&mut m, PadButton::Down);
        assert_eq!(
            press(&mut m, PadButton::Cross),
            Some(ConnectAction::Join {
                addr: "192.168.1.4:7462".into(),
                room: RoomCode::parse("K7QX2M").unwrap(),
                name: "Vahn".into(),
            })
        );
    }

    #[test]
    fn host_takes_the_port_and_a_browser_offers_only_join() {
        let mut m = ConnectMenu::new(true, "");
        assert_eq!(m.menu_rows()[m.cursor()].label, "Host a room");
        press(&mut m, PadButton::Up);
        press(&mut m, PadButton::Right);
        press(&mut m, PadButton::Down);
        assert_eq!(
            press(&mut m, PadButton::Cross),
            Some(ConnectAction::Host {
                port: DEFAULT_PORT + 1,
                name: "Player".into()
            })
        );
        let web = ConnectMenu::new(false, "");
        assert!(web.menu_rows().iter().all(|r| !r.label.starts_with("Host")));
        let mut m = ConnectMenu::new(false, "");
        for _ in 0..3 {
            press(&mut m, PadButton::Down);
        }
        assert_eq!(press(&mut m, PadButton::Cross), None);
        assert!(m.notice.is_some(), "no address yet");
    }
}

//! The battle **message banner**: the top-of-screen line two HUD screen
//! elements carry - `0x59` (a Seru absorbed on a killing blow) and `0x65` (a
//! Seru spell's magic level went up).
//!
//! Both are ordinary screen-element records of the `0x80076C10` placement
//! table, raised and unloaded through the element spawner `FUN_801D8DE8`
//! like every other HUD element, and both share one string: the battle-result
//! message builder `FUN_801D84C0` points each record's `+0x14` content word at
//! the context's message buffer `ctx + 0x1F9` (`sw v1,0x86c(a0)` and
//! `sw v1,0x98c(a0)` at `0x801D850C` / `0x801D8514`, `a0 = 0x80076C10`, i.e.
//! record `0x59 * 0x18 + 0x14` and record `0x65 * 0x18 + 0x14`). The two
//! records carry the same geometry - seat A `(16, -24)`, seat B `(16, 14)`,
//! width `280`, kind `3` - so a raise (`mode 0`, spawn at seat A) glides the
//! framed line down onto the pen the port's top banner already uses, and the
//! unload (`mode 1`) glides it back out.
//!
//! What differs is who writes the buffer:
//!
//! * `0x59`: the spawner's own `0x59` arm, on `mode == 0` only
//!   (`bne s5,zero` at `0x801D914C`), composes `prefix[char - 1] +
//!   spell_name[seru + 0x80] + suffix` ([`legaia_game_tables::absorb_caption`]).
//! * `0x65`: `FUN_801F452C` composes `<spell>'s magic level increased.`
//!   before the raise ([`legaia_engine_battle::magic_xp::magic_level_increased_message`]).
//!
//! A third element shares the widget: `0x66`, the **timed** message. Its
//! raisers point record `0x66`'s content word (`0x800775B4`) at a fixed
//! string in the battle overlay's own data - the counterattack swap of the
//! strike loop at `s_Counterattack_successful_801CED18`, the "No effect."
//! pass `FUN_801F3C34` at `0x801CFA20` - set the hold `0x801F6964`, and raise
//! it with `FUN_801D8DE8(0x66, 0)`. The battle frame driver `FUN_80046A20`
//! counts the hold down by the frame byte after every action-SM step and
//! unloads the element when it runs out (`0x80047058..0x80047098`).
//!
//! The port keeps the composed line on [`legaia_engine_battle_loop::battle_state::BattleState::message_banner`]
//! from the raise to the matching unload, and both hosts draw it through
//! `legaia_engine_battle_hud::battle_banner_message` into the top banner widget.

use super::*;

/// The battle overlay's (PROT 0898) load base: a timed message's content word
/// is a pointer into its data.
const BATTLE_OVERLAY_BASE: u32 = 0x801C_E818;

impl World {
    /// The `FUN_801D8DE8` raise / unload for the two message elements. Other
    /// element ids are not this banner's and are ignored.
    ///
    /// REF: FUN_801D8DE8 (`0x801D9154..0x801D91D0`, the `0x59` compose arm)
    pub(in crate::world) fn message_banner_ui_element(&mut self, element: u8, mode: u8) {
        use legaia_engine_battle_vm::battle_action::RUN_MESSAGE_ELEMENT;
        if element == RUN_MESSAGE_ELEMENT {
            if mode & 1 != 0 {
                self.battle.unload_message_banner(element);
            } else if let Some(text) = self.run_message_text() {
                self.battle.message_banner = Some(BattleMessageBanner::raised(element, text, 0));
            }
            return;
        }
        if element != ABSORB_BANNER_ELEMENT
            && element != MAGIC_LEVEL_BANNER_ELEMENT
            && element != TIMED_MESSAGE_ELEMENT
        {
            return;
        }
        if mode & 1 != 0 {
            if element == ABSORB_BANNER_ELEMENT {
                // Its one unload, the absorb hold's end, wipes the element
                // list first (`jal 0x801D99BC` at `0x801E640C`, the unload at
                // `0x801E6418`): the teardown's closing records go, and the
                // line's is the list's only one.
                self.battle.drop_closed_action_hud();
            }
            self.battle.unload_message_banner(element);
            return;
        }
        if element == ABSORB_BANNER_ELEMENT
            && let Some(text) = self.absorb_banner_text()
        {
            self.battle.message_banner = Some(BattleMessageBanner::raised(element, text, 0));
        }
        // The action SM's one raise of the timed element is the "No effect."
        // pass (`FUN_801F3C34`). It stores no hold: its id goes into
        // `ctx[+0x18]`, and the action's teardown unloads it.
        if element == TIMED_MESSAGE_ELEMENT && self.battle.message_banner.is_none() {
            self.raise_timed_message(
                legaia_engine_battle_vm::move_no_effect_guard::NO_EFFECT_TEXT_VA,
                0,
            );
        }
    }

    /// The run band's outcome line for record `0x43`: the escaped or the
    /// could-not-escape buffer `FUN_801D84C0` built, whichever the escape
    /// roll pointed the record's content word `0x8007726C` at (the port
    /// carries the roll's outcome on `battle_ctx.absorbed_seru` from the
    /// band's `0x64` roll on). A monster seat's flight raises its own line
    /// ([`Self::monster_fled_text`]). `None` without the disc pool.
    ///
    /// REF: FUN_801E791C (`0x801E7B38` / `0x801E7B84`, the two pointer stores)
    fn run_message_text(&self) -> Option<String> {
        let text = self.tables.escape_text.as_ref()?;
        if self.battle_ctx.active_actor >= self.party.party_count {
            return self.monster_fled_text(&text.monster_fled);
        }
        let seats: [u8; 3] = std::array::from_fn(|i| {
            if i < usize::from(self.party.party_count) {
                (self.party_roster_slot(i) as u8).wrapping_add(1)
            } else {
                0
            }
        });
        let subject = legaia_engine_battle_vm::battle_party_panel::result_subject(seats);
        let lead = self
            .party
            .roster
            .members
            .get(self.party_roster_slot(0))
            .map(|m| m.name())
            .filter(|n| !n.trim().is_empty())?;
        Some(text.compose(subject, &lead, self.battle_ctx.absorbed_seru != 0))
    }

    /// A fleeing monster's line: its display name `+0x1BC`, the element plate
    /// the archive name opens with included (`FUN_8003CA78` copies it raw at
    /// `0x801E78E0`), and the takedown's `tail`.
    ///
    /// REF: FUN_801E7824 (`0x801E78CC..0x801E78F8`)
    fn monster_fled_text(&self, tail: &str) -> Option<String> {
        if tail.is_empty() {
            return None;
        }
        let slot = self.battle_ctx.active_actor;
        let name = self.battle_monster_name(slot, usize::from(self.party.party_count.clamp(1, 3)));
        let plate = self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id))
            .and_then(|d| d.plaque_badge)
            .and_then(|b| b.checked_add(b'A'))
            .filter(u8::is_ascii_uppercase);
        Some(match plate {
            Some(letter) => format!("^{} {name}{tail}", letter as char),
            None => format!("{name}{tail}"),
        })
    }

    /// Raise the timed message: record `0x66`'s content word pointed at the
    /// battle-overlay string `va`, the hold `0x801F6964 = hold`, and the
    /// element raised. The text is read off the loaded PROT 0898 image (the
    /// string is game text, so the port never carries it); without the
    /// image, or for a pointer outside it, nothing is raised.
    pub fn raise_timed_message(&mut self, va: u32, hold: i32) -> bool {
        let Some(text) = self.battle_overlay_string(va) else {
            return false;
        };
        self.battle.message_banner = Some(BattleMessageBanner::raised(
            TIMED_MESSAGE_ELEMENT,
            text,
            hold,
        ));
        true
    }

    /// The NUL-terminated string at `va` in the battle overlay image, an
    /// accented letter as the `char` of its font byte.
    pub fn battle_overlay_string(&self, va: u32) -> Option<String> {
        let off = va.checked_sub(BATTLE_OVERLAY_BASE)? as usize;
        let bytes = self.tables.move_power_overlay.as_deref()?.get(off..)?;
        let end = bytes.iter().position(|&b| b == 0)?;
        let s = bytes.get(..end)?;
        (!s.is_empty()
            && s.iter()
                .all(|&b| legaia_game_tables::menu_pool::is_glyph(b)))
        .then(|| s.iter().map(|&b| char::from(b)).collect())
    }

    /// The `0x59` line for the Seru staged in `ctx[+0x269]` (the engine's
    /// `absorbed_seru`) and the acting seat's character. `None` without a
    /// staged Seru. Without the disc caption table the line degrades to the
    /// Seru's name alone rather than to invented prose.
    /// Spell `id`'s name as the banner composers copy it: the raw table
    /// string, element plate included. Retail's name opens with the `0xCE`
    /// icon escape (`0xCE 0x14 0x20 'G' ...`), the string copy
    /// `FUN_8003CA78` carries it into the message buffer, and the banner
    /// draws the plate in front of the text. The port's names are the
    /// escape-free display form, so the plate goes back in as the authoring
    /// markup it was written in (`^A ` - the preprocessor `FUN_80036514`
    /// turns `^X` into `0xCE (X - 0x2D)`), which the banner's layout
    /// expands again (`engine-ui::battle_hud_chrome`).
    pub(in crate::world) fn spell_banner_name(&self, spell: u8) -> String {
        let name = self
            .tables
            .spell_catalog
            .get(spell)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| format!("Spell {spell:#04X}"));
        let icon = self
            .menu
            .text
            .as_ref()
            .and_then(|t| t.spell_names.as_ref())
            .and_then(|t| t.icon(spell))
            .and_then(|op| op.checked_add(0x2D))
            .filter(u8::is_ascii_uppercase);
        match icon {
            Some(letter) => format!("^{} {name}", letter as char),
            None => name,
        }
    }

    fn absorb_banner_text(&self) -> Option<String> {
        let seru = self.battle_ctx.absorbed_seru;
        if seru == 0 {
            return None;
        }
        let spell = seru.wrapping_add(0x80);
        let name = self.spell_banner_name(spell);
        // `0x8007BD10[seat]` is a 1-based character id; the roster slot is
        // that id minus one.
        let char_id = self.party_roster_slot(usize::from(self.battle_ctx.active_actor)) as u8 + 1;
        Some(
            self.tables
                .absorb_caption
                .as_ref()
                .and_then(|c| c.compose(char_id, &name))
                .unwrap_or(name),
        )
    }
}

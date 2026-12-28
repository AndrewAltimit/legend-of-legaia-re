//! What a minigame round leaves in the player's purse: the casino coins and
//! the fishing record of the running game. The minigames page reads them out
//! of the framed play page, so that coins and points won there reach the save
//! the visitor loaded.

use legaia_engine_fishing::fishing::{FishingPersist, FishingRecord, lure_item_id, rod_item_id};
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

/// Lures handed out with a carried record: the bag's own cap.
const LURE_STOCK: u8 = 99;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// `{coins, fishing:{points, lure, rod, best, best_fish, casts,
    /// purchased}}`, the fishing half in `card_fishing_json`'s shape. A
    /// running slot machine or pond keeps its own copy until the player
    /// leaves, and that copy is the one read. `null` before a scene is up.
    pub fn play_mg_wallet_json(&self) -> String {
        let Some(host) = self.scene_host.host() else {
            return "null".to_string();
        };
        let m = &host.world.minigames;
        let coins = match &m.slot_machine {
            Some(s) => i64::from(s.balance().max(0)),
            None => i64::from(m.casino_coins),
        };
        let f = match &m.fishing {
            Some(s) => s.persist(),
            None => host.world.fishing_persist(),
        };
        serde_json::json!({
            "coins": coins,
            "fishing": {
                "points": f.record.points,
                "lure": f.lure,
                "rod": f.rod,
                "best": f.record.best_points,
                "best_fish": f.record.best_fish,
                "casts": f.casts,
                "purchased": f.purchased_mask,
            },
        })
        .to_string()
    }

    /// Start from a save's fishing record, with the lure and the rod it names
    /// in the bag: the engine's own game is a new one and owns neither.
    #[allow(clippy::too_many_arguments)]
    pub fn play_mg_set_fishing_record(
        &mut self,
        points: i32,
        lure: u32,
        rod: i32,
        best: i32,
        best_fish: u32,
        casts: i32,
        purchased: u32,
    ) -> bool {
        let Some(host) = self.scene_host.host_mut() else {
            return false;
        };
        let (lure, rod) = (lure.min(2), rod.clamp(0, 2));
        let bag = &mut host.world.party.inventory;
        bag.insert(lure_item_id(lure) as u8, LURE_STOCK);
        bag.entry(rod_item_id(rod as u32) as u8).or_insert(1);
        host.world.bank_fishing_persist(FishingPersist {
            lure,
            rod,
            casts,
            record: FishingRecord {
                points,
                best_points: best,
                best_fish: best_fish as usize,
            },
            purchased_mask: purchased,
        });
        true
    }
}

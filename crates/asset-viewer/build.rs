//! The Windows executable carries Legaia Explorer's icon, the one its windows
//! show too (`window_icon_rgba`); other targets build nothing here.

fn main() {
    legaia_app_theme::win_icon::embed_in_bins(legaia_app_theme::icons::EXPLORER_ICO);
}

//! Renders the KONJYN menu once — used for the README screenshot.
//!
//! Run it with `KONJYN_ASCII=1` when capturing with tools whose font lacks the
//! Unicode box-drawing glyphs:
//!
//! ```sh
//! cargo build --release --examples
//! KONJYN_ASCII=1 termshot -f screenshots/menu.png -- \
//!   sh -c './target/release/examples/menu_preview'
//! ```

fn main() {
    konjyn::ui::screen(None);
}

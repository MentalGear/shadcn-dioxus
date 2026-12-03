use dioxus::prelude::*;

// `supra-ui add <name>` writes each component into `src/components/`.
mod components;

// After your first `supra-ui add`, the shared theme exists at `assets/dx-components-theme.css`.
// Link it once in `App` by adding the line below (before that the file does not exist, and `asset!`
// refuses to compile for a missing file):
//
//     document::Link { rel: "stylesheet", href: asset!("/assets/dx-components-theme.css") }

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        main {
            h1 { "{{project-name}}" }
            p { "Add a component with `supra-ui add button`, then use it from here." }
        }
    }
}

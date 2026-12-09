//! SWEX JSON import screen: file picker + drag & drop, fully client-side.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{DragEvent, FileReader, HtmlInputElement};

use crate::state::AppState;
use model::PlayerBox;

/// Read the first file of an `<input type=file>` change event and parse it.
fn handle_input(state: AppState, input: HtmlInputElement) {
    let Some(file) = input.files().and_then(|l| l.get(0)) else {
        return;
    };
    read_and_parse(state, file);
}

fn read_and_parse(state: AppState, file: web_sys::File) {
    let name = file.name();
    let reader = match FileReader::new() {
        Ok(r) => r,
        Err(e) => {
            state.set_import_error(format!("FileReader indisponible : {e:?}"));
            return;
        }
    };
    // Clone the JsValue handle so the closure can read the result after the
    // `reader` itself has been borrowed by `set_onload`.
    let reader_in_closure = reader.clone();
    let name_in_log = name.clone();
    let name_in_parse = name.clone();
    // AppState is Clone + Copy-like (it wraps Rc/RefCell handles), so cloning it
    // into the closure is cheap and does NOT make the closure FnOnce.
    let state2 = state.clone();
    let onload = Closure::wrap(Box::new(move |e: web_sys::ProgressEvent| {
        let _ = e;
        let Some(result) = reader_in_closure.result().ok() else {
            state2.set_import_error("Lecture du fichier impossible.".into());
            return;
        };
        let Some(text) = result.as_string() else {
            state2.set_import_error("Le fichier n'est pas du texte (UTF-8).".into());
            return;
        };
        match PlayerBox::from_swx_json(&text) {
            Ok(bx) => {
                leptos::logging::log!("SWEX importé : {} monstres, {} runes, {} artefacts ({})", bx.monsters.len(), bx.runes.len(), bx.artifacts.len(), name_in_log);
                // set_box() switches screen to Profil. Wrap it in
                // queueMicrotask so it runs as a plain JS microtask: in a
                // +atomics build, any leptos reactive update that internally
                // goes through js-sys' multithread executor would throw
                // "[object Int32Array] is not a shared typed array" when the
                // page is not crossOriginIsolated, and the screen would never
                // change (stuck on the import page).
                // Wrap `bx` in an Option so the inner closure can `take()` it
                // without moving it out of the outer closure's environment
                // (which would make the outer closure FnOnce).
                let state_for_cb = state2.clone();
                let mut bx_opt = Some(bx);
                let cb = Closure::wrap(Box::new(move || {
                    if let Some(bx) = bx_opt.take() {
                        state_for_cb.set_box(bx);
                    }
                }) as Box<dyn FnMut()>);
                if let Some(w) = web_sys::window() {
                    // into_js_value() transfers ownership of the closure to
                    // the JS side: queueMicrotask keeps the Function alive
                    // until it runs, then JS GC releases the WASM closure.
                    // No forget()/leak needed.
                    let f: js_sys::Function = cb.into_js_value().unchecked_into();
                    w.queue_microtask(&f);
                }
            }
            Err(err) => {
                state2.set_import_error(format!(
                    "JSON invalide pour un export SWEX ({name_in_parse}) : {err}"
                ));
            }
        }
    }) as Box<dyn FnMut(web_sys::ProgressEvent)>);
    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let state3 = state.clone();
    let name_in_err = name.clone();
    let onerror = Closure::wrap(Box::new(move |_: web_sys::ProgressEvent| {
        state3.set_import_error(format!("Erreur de lecture du fichier {name_in_err}."));
    }) as Box<dyn FnMut(web_sys::ProgressEvent)>);
    reader.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    onerror.forget();

    if reader.read_as_text(&file).is_err() {
        state.set_import_error(format!("Impossible de lire {name}."));
    }
}

/// Import screen component.
#[component]
pub fn ImportScreen(state: AppState) -> impl IntoView {
    let st_input = state.clone();
    let on_input = move |ev: leptos::ev::Event| {
        let input: HtmlInputElement = ev.target().unwrap().unchecked_into();
        handle_input(st_input.clone(), input);
    };

    // Drag & drop handlers.
    let st_drop = state.clone();
    let on_drop = move |ev: DragEvent| {
        ev.prevent_default();
        ev.stop_propagation();
        if let Some(dt) = ev.data_transfer() {
            if let Some(file) = dt.files().and_then(|l| l.get(0)) {
                read_and_parse(st_drop.clone(), file);
            }
        }
    };
    let on_dragover = move |ev: DragEvent| {
        ev.prevent_default();
        ev.stop_propagation();
    };

    let error = state.import_error;
    let has_box = move || state.box_.get().is_some();

    view! {
        <section>
            <h2>"Importer un export SWEX"</h2>
            <p style="color:#555">
                "Glissez-déposez votre fichier JSON (export Summoners War Exporter) ou choisissez-le ci-dessous. "
                "Tout reste dans votre navigateur : aucune donnée n'est envoyée sur un serveur."
            </p>

            <div
                on:drop=on_drop
                on:dragover=on_dragover
                style="border: 2px dashed #888; border-radius: 8px; padding: 2rem; text-align: center; background: #fafafa;"
            >
                <p>"Déposez le fichier .json ici"</p>
                <p>"ou"</p>
                <label>
                    <input type="file" accept=".json,application/json" on:change=on_input />
                </label>
            </div>

            {move || error.get().map(|e| view! {
                <p style="color:#b00; background:#fee; padding:0.5rem 1rem; border-radius:6px; margin-top:1rem;">
                    {e}
                </p>
            })}

            {move || has_box().then(|| view! {
                <p style="color:#080; margin-top:1rem;">
                    "Export déjà chargé — utilisez le menu pour consulter la box, les runes, les artefacts et les reliques."
                </p>
            })}

            <details style="margin-top:2rem; color:#666; font-size:0.9rem;">
                <summary>"Comment exporter depuis SWEX ?"</summary>
                <ol>
                    <li>"Installez l'addon Summoners War Exporter (SWEX) dans votre navigateur."</li>
                    <li>"Connectez-vous au jeu, l'addon collecte vos données."</li>
                    <li>"Ouvrez SWEX → onglet Export → téléchargez le fichier JSON."</li>
                    <li>"Importez ce fichier ici."</li>
                </ol>
            </details>
        </section>
    }
}

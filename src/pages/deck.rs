//! Deck detail page

use crate::invoke::invoke;
use crate::types::{CardDisplay, CreateNoteResult, DeckWithCounts, NoteType};
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use regex_lite::Regex;
use serde::Serialize;

/// Deck detail page showing cards and editor
#[component]
pub fn DeckPage() -> impl IntoView {
    let params = use_params_map();
    let deck_id = Memo::new(move |_| params.read().get("id").unwrap_or_default());

    let (refresh_trigger, set_refresh_trigger) = signal(0u32);
    let (show_editor, set_show_editor) = signal(false);
    let (editor_type, set_editor_type) = signal(EditorType::Basic);

    // Fetch deck info
    let deck = LocalResource::new(move || {
        let id = deck_id.get();
        async move {
            #[derive(Serialize)]
            struct Args {
                id: String,
            }
            invoke::<_, DeckWithCounts>("get_deck", &Args { id }).await
        }
    });

    // Fetch cards
    let cards = LocalResource::new(move || {
        let id = deck_id.get();
        let _ = refresh_trigger.get();
        async move {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Args {
                deck_id: String,
            }
            invoke::<_, Vec<CardDisplay>>("get_cards_for_deck", &Args { deck_id: id }).await
        }
    });

    let refresh = move || set_refresh_trigger.update(|n| *n += 1);

    let open_basic_editor = move |_| {
        set_editor_type.set(EditorType::Basic);
        set_show_editor.set(true);
    };

    let open_cloze_editor = move |_| {
        set_editor_type.set(EditorType::Cloze);
        set_show_editor.set(true);
    };

    let close_editor = move || set_show_editor.set(false);

    let on_card_created = move || {
        set_show_editor.set(false);
        refresh();
    };

    view! {
        <div class="deck-page">
            <header class="header">
                <a href="/" class="back-link">"← Back"</a>
                <Suspense fallback=|| view! { <h1>"Loading..."</h1> }>
                    {move || deck.get().map(|result| {
                        match &*result {
                            Ok(d) => view! { <h1>{d.name.clone()}</h1> }.into_any(),
                            Err(_) => view! { <h1>"Deck"</h1> }.into_any(),
                        }
                    })}
                </Suspense>
            </header>

            // Action buttons
            <div class="deck-actions">
                <a href=format!("/review/{}", deck_id.get()) class="btn btn-primary">
                    "Study"
                </a>
                <button class="btn" on:click=open_basic_editor>
                    "+ Basic Card"
                </button>
                <button class="btn" on:click=open_cloze_editor>
                    "+ Cloze Card"
                </button>
            </div>

            // Card list
            <section class="card-list">
                <Suspense fallback=move || view! { <p class="loading">"Loading cards..."</p> }>
                    {move || {
                        cards.get().map(|result| {
                            match &*result {
                                Ok(cards) => {
                                    if cards.is_empty() {
                                        view! {
                                            <div class="empty-state">
                                                <p>"No cards yet. Create your first card!"</p>
                                            </div>
                                        }.into_any()
                                    } else {
                                        let card_count = cards.len();
                                        let total = deck.get()
                                            .and_then(|r| r.as_ref().ok().map(|d| d.total))
                                            .unwrap_or(card_count as u32);
                                        let has_more = total > card_count as u32;
                                        view! {
                                            <CardListView cards=cards.clone() on_delete=refresh />
                                            <Show when=move || has_more>
                                                <p class="text-secondary mt-md">
                                                    "Showing " {card_count} " of " {total} " cards. Use Study to review all cards."
                                                </p>
                                            </Show>
                                        }.into_any()
                                    }
                                }
                                Err(e) => view! {
                                    <p class="text-error">"Error loading cards: " {e.clone()}</p>
                                }.into_any(),
                            }
                        })
                    }}
                </Suspense>
            </section>

            // Editor modal
            <Show when=move || show_editor.get()>
                <Modal on_close=close_editor>
                    {move || {
                        match editor_type.get() {
                            EditorType::Basic => view! {
                                <BasicEditor deck_id=deck_id.get() on_created=on_card_created />
                            }.into_any(),
                            EditorType::Cloze => view! {
                                <ClozeEditor deck_id=deck_id.get() on_created=on_card_created />
                            }.into_any(),
                        }
                    }}
                </Modal>
            </Show>
        </div>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum EditorType {
    Basic,
    Cloze,
}

/// List of cards
#[component]
fn CardListView(
    cards: Vec<CardDisplay>,
    on_delete: impl Fn() + 'static + Copy + Send,
) -> impl IntoView {
    view! {
        <div class="card-items">
            <For
                each=move || cards.clone()
                key=|card| card.id.clone()
                let:card
            >
                <CardItem card=card on_delete=on_delete />
            </For>
        </div>
    }
}

/// Single card item
#[component]
fn CardItem(card: CardDisplay, on_delete: impl Fn() + 'static + Copy + Send) -> impl IntoView {
    let (deleting, set_deleting) = signal(false);
    let note_id = card.note_id.clone();

    let delete = move |_| {
        let note_id = note_id.clone();
        set_deleting.set(true);

        leptos::task::spawn_local(async move {
            #[derive(Serialize)]
            struct Args {
                id: String,
            }
            let result = invoke::<_, ()>("delete_note", &Args { id: note_id }).await;
            set_deleting.set(false);
            if result.is_ok() {
                on_delete();
            }
        });
    };

    let state_class = match card.state.as_str() {
        "New" => "state-new",
        "Learning" => "state-learning",
        "Review" => "state-review",
        "Relearning" => "state-relearning",
        _ => "state-new",
    };

    // Strip HTML tags for list view - only show plain text preview
    let front_text = strip_html(&card.front);
    let back_text = strip_html(&card.back);
    view! {
        <div class="card-list-item">
            <div class="card-content">
                <div class="card-front">{truncate(&front_text, 80)}</div>
                <div class="card-back">{truncate(&back_text, 60)}</div>
            </div>
            <div class="card-meta">
                <span class=format!("card-state {}", state_class)>{card.state.clone()}</span>
                <button
                    class="btn btn-small btn-danger"
                    on:click=delete
                    disabled=move || deleting.get()
                >
                    {move || if deleting.get() { "..." } else { "Delete" }}
                </button>
            </div>
        </div>
    }
}

/// Modal component
#[component]
fn Modal(on_close: impl Fn() + 'static + Copy, children: Children) -> impl IntoView {
    let close_on_overlay = move |_| on_close();

    let stop_propagation = move |ev: leptos::ev::MouseEvent| {
        ev.stop_propagation();
    };

    view! {
        <div class="modal-overlay" on:click=close_on_overlay>
            <div class="modal" on:click=stop_propagation>
                <button class="modal-close" on:click=move |_| on_close()>"×"</button>
                {children()}
            </div>
        </div>
    }
}

/// Basic card editor
#[component]
fn BasicEditor(deck_id: String, on_created: impl Fn() + 'static + Copy) -> impl IntoView {
    let (front, set_front) = signal(String::new());
    let (back, set_back) = signal(String::new());
    let (reversed, set_reversed) = signal(false);
    let (error, set_error) = signal(Option::<String>::None);
    let (warnings, set_warnings) = signal(Vec::<String>::new());
    let (loading, set_loading) = signal(false);

    let deck_id_clone = deck_id.clone();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();

        let front_val = front.get();
        let back_val = back.get();

        if front_val.trim().is_empty() {
            set_error.set(Some("Front cannot be empty".to_string()));
            return;
        }
        if back_val.trim().is_empty() {
            set_error.set(Some("Back cannot be empty".to_string()));
            return;
        }

        set_loading.set(true);
        set_error.set(None);

        let deck_id = deck_id_clone.clone();
        let note_type = NoteType::Basic {
            front: front_val,
            back: back_val,
            reversed: reversed.get(),
        };

        leptos::task::spawn_local(async move {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Args {
                deck_id: String,
                note_type: NoteType,
            }
            let result =
                invoke::<_, CreateNoteResult>("create_note", &Args { deck_id, note_type }).await;
            set_loading.set(false);

            match result {
                Ok(res) => {
                    if !res.warnings.is_empty() {
                        set_warnings.set(res.warnings);
                    }
                    on_created();
                }
                Err(e) => {
                    set_error.set(Some(e));
                }
            }
        });
    };

    view! {
        <form class="editor-form" on:submit=submit>
            <h2>"Create Basic Card"</h2>

            <div class="form-group">
                <label for="front">"Front"</label>
                <textarea
                    id="front"
                    placeholder="Question or prompt..."
                    prop:value=move || front.get()
                    on:input=move |ev| set_front.set(event_target_value(&ev))
                    disabled=move || loading.get()
                    rows="3"
                />
            </div>

            <div class="form-group">
                <label for="back">"Back"</label>
                <textarea
                    id="back"
                    placeholder="Answer..."
                    prop:value=move || back.get()
                    on:input=move |ev| set_back.set(event_target_value(&ev))
                    disabled=move || loading.get()
                    rows="3"
                />
            </div>

            <div class="form-group checkbox-group">
                <label>
                    <input
                        type="checkbox"
                        prop:checked=move || reversed.get()
                        on:change=move |ev| set_reversed.set(event_target_checked(&ev))
                        disabled=move || loading.get()
                    />
                    " Also create reverse card (back → front)"
                </label>
            </div>

            {move || error.get().map(|e| view! { <p class="text-error">{e}</p> })}
            {move || {
                let w = warnings.get();
                if !w.is_empty() {
                    Some(view! {
                        <div class="quality-warnings">
                            <For each=move || w.clone() key=|w| w.clone() let:warning>
                                <p class="quality-warning">{warning}</p>
                            </For>
                        </div>
                    })
                } else {
                    None
                }
            }}

            <button type="submit" class="btn btn-primary" disabled=move || loading.get()>
                {move || if loading.get() { "Creating..." } else { "Create Card" }}
            </button>
        </form>
    }
}

/// Cloze card editor
#[component]
fn ClozeEditor(deck_id: String, on_created: impl Fn() + 'static + Copy) -> impl IntoView {
    let (text, set_text) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let (warnings, set_warnings) = signal(Vec::<String>::new());
    let (loading, set_loading) = signal(false);

    // Count cloze deletions for preview
    let cloze_count = Memo::new(move |_| {
        let t = text.get();
        let re = regex_lite::Regex::new(r"\{\{c\d+::").unwrap();
        re.find_iter(&t).count()
    });

    let deck_id_clone = deck_id.clone();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();

        let text_val = text.get();

        if text_val.trim().is_empty() {
            set_error.set(Some("Text cannot be empty".to_string()));
            return;
        }

        if cloze_count.get() == 0 {
            set_error.set(Some(
                "No cloze deletions found. Use {{c1::text}} syntax.".to_string(),
            ));
            return;
        }

        set_loading.set(true);
        set_error.set(None);

        let deck_id = deck_id_clone.clone();
        let note_type = NoteType::Cloze { text: text_val };

        leptos::task::spawn_local(async move {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Args {
                deck_id: String,
                note_type: NoteType,
            }
            let result =
                invoke::<_, CreateNoteResult>("create_note", &Args { deck_id, note_type }).await;
            set_loading.set(false);

            match result {
                Ok(res) => {
                    if !res.warnings.is_empty() {
                        set_warnings.set(res.warnings);
                    }
                    on_created();
                }
                Err(e) => {
                    set_error.set(Some(e));
                }
            }
        });
    };

    view! {
        <form class="editor-form" on:submit=submit>
            <h2>"Create Cloze Card"</h2>

            <div class="form-group">
                <label for="text">"Text with cloze deletions"</label>
                <textarea
                    id="text"
                    placeholder="El {{c1::perro}} es {{c2::grande}}"
                    prop:value=move || text.get()
                    on:input=move |ev| set_text.set(event_target_value(&ev))
                    disabled=move || loading.get()
                    rows="4"
                />
                <p class="help-text">
                    "Use " <code>"{{c1::text}}"</code> " to create deletions. "
                    "Each number creates a separate card."
                </p>
            </div>

            <div class="cloze-preview">
                <p class="preview-label">
                    "Cards to create: " <strong>{move || cloze_count.get()}</strong>
                </p>
            </div>

            {move || error.get().map(|e| view! { <p class="text-error">{e}</p> })}
            {move || {
                let w = warnings.get();
                if !w.is_empty() {
                    Some(view! {
                        <div class="quality-warnings">
                            <For each=move || w.clone() key=|w| w.clone() let:warning>
                                <p class="quality-warning">{warning}</p>
                            </For>
                        </div>
                    })
                } else {
                    None
                }
            }}

            <button type="submit" class="btn btn-primary" disabled=move || loading.get()>
                {move || if loading.get() { "Creating..." } else { "Create Card" }}
            </button>
        </form>
    }
}

/// Strip HTML tags from content for plain text display
fn strip_html(html: &str) -> String {
    // Simple regex-based HTML stripping
    let re = Regex::new(r"<[^>]+>").unwrap();
    let text = re.replace_all(html, "");
    // Also clean up [sound:...] references
    let sound_re = Regex::new(r"\[sound:[^\]]+\]").unwrap();
    sound_re.replace_all(&text, "").trim().to_string()
}

/// Truncate text to max length with ellipsis
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.min(s.len())])
    }
}

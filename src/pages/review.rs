//! Review session page

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use web_sys::KeyboardEvent;

use crate::invoke::invoke;
use crate::types::{ReviewCard, ReviewResult, StudySession};

/// Review session page
#[component]
pub fn ReviewPage() -> impl IntoView {
    let params = use_params_map();
    let deck_id = move || params.read().get("id").unwrap_or_default();

    // Session state
    let (session, set_session) = signal::<Option<StudySession>>(None);
    let (current_card, set_current_card) = signal::<Option<ReviewCard>>(None);
    let (is_flipped, set_flipped) = signal(false);
    let (is_loading, set_loading) = signal(true);
    let (session_complete, set_session_complete) = signal(false);
    let (cards_reviewed, set_cards_reviewed) = signal(0u32);
    let (review_start_time, set_review_start_time) = signal::<Option<f64>>(None);

    // Load session and first card
    Effect::new(move |_| {
        let id = deck_id();
        if id.is_empty() {
            return;
        }

        set_loading.set(true);
        leptos::task::spawn_local(async move {
            // Get session info
            if let Ok(sess) = invoke::<_, StudySession>(
                "get_study_session",
                &DeckIdArg {
                    deck_id: id.clone(),
                },
            )
            .await
            {
                set_session.set(Some(sess));
            }

            // Get first card
            match invoke::<_, Option<ReviewCard>>(
                "get_next_review_card",
                &DeckIdArg { deck_id: id },
            )
            .await
            {
                Ok(Some(card)) => {
                    set_current_card.set(Some(card));
                    set_review_start_time.set(Some(now_ms()));
                }
                Ok(None) => {
                    set_session_complete.set(true);
                }
                Err(_) => {}
            }
            set_loading.set(false);
        });
    });

    // Submit review and load next card
    let submit_rating = move |rating: &'static str| {
        let card = current_card.get();
        let id = deck_id();
        if card.is_none() || id.is_empty() {
            return;
        }

        let card = card.unwrap();
        let response_time = review_start_time
            .get()
            .map(|start| (now_ms() - start) as u32);

        set_loading.set(true);
        set_flipped.set(false);

        leptos::task::spawn_local(async move {
            let args = SubmitReviewArgs {
                card_id: card.id.clone(),
                rating: rating.to_string(),
                response_time_ms: response_time,
            };

            if let Ok(result) = invoke::<_, ReviewResult>("submit_review", &args).await {
                set_cards_reviewed.update(|n| *n += 1);

                if result.session_complete {
                    set_session_complete.set(true);
                    set_current_card.set(None);
                } else {
                    // Fetch next card
                    match invoke::<_, Option<ReviewCard>>(
                        "get_next_review_card",
                        &DeckIdArg { deck_id: id },
                    )
                    .await
                    {
                        Ok(Some(card)) => {
                            set_current_card.set(Some(card));
                            set_review_start_time.set(Some(now_ms()));
                        }
                        Ok(None) => {
                            set_session_complete.set(true);
                            set_current_card.set(None);
                        }
                        Err(_) => {}
                    }
                }
            }
            set_loading.set(false);
        });
    };

    // Flip card action
    let flip_card = move || {
        if current_card.get().is_some() && !is_flipped.get() {
            set_flipped.set(true);
        }
    };

    // Keyboard handler
    let on_keydown = move |ev: KeyboardEvent| {
        if is_loading.get() || session_complete.get() {
            return;
        }

        let key = ev.key();
        let flipped = is_flipped.get();

        match key.as_str() {
            // Space: flip or submit Good
            " " => {
                ev.prevent_default();
                if flipped {
                    submit_rating("good");
                } else {
                    flip_card();
                }
            }
            // Number keys when flipped
            "1" if flipped => submit_rating("again"),
            "2" if flipped => submit_rating("good"),
            "3" if flipped => submit_rating("easy"),
            // Vim keys
            "j" => {
                ev.prevent_default();
                if flipped {
                    submit_rating("good");
                } else {
                    flip_card();
                }
            }
            "k" if flipped => submit_rating("again"),
            "l" if flipped => submit_rating("easy"),
            _ => {}
        }
    };

    // Focus trap for keyboard
    let container_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = container_ref.get() {
            let _ = el.focus();
        }
    });

    view! {
        <div
            class="review-page"
            tabindex="0"
            node_ref=container_ref
            on:keydown=on_keydown
        >
            <header class="review-header">
                <a href="/" class="back-link">"← Exit"</a>
                <div class="session-info">
                    {move || session.get().map(|s| view! {
                        <span class="deck-name">{s.deck_name}</span>
                        <span class="time-estimate">"~" {s.estimated_minutes} " min"</span>
                    })}
                </div>
                <div class="progress-counter">
                    {move || format!("{} reviewed", cards_reviewed.get())}
                </div>
            </header>

            <section class="review-content">
                {move || {
                    if is_loading.get() && current_card.get().is_none() {
                        view! { <div class="loading">"Loading..."</div> }.into_any()
                    } else if session_complete.get() {
                        view! {
                            <div class="session-complete">
                                <h2>"Done for today!"</h2>
                                <p class="reviewed-count">"You reviewed " {cards_reviewed.get()} " cards"</p>
                                <a href="/" class="btn">"Back to Decks"</a>
                            </div>
                        }.into_any()
                    } else if let Some(card) = current_card.get() {
                        let flipped = is_flipped.get();
                        let front_html = card.front.clone();
                        let back_html = card.back.clone();
                        view! {
                            <div class="review-card" class:flipped=flipped>
                                <div class="card-content">
                                    <div class="front" inner_html=front_html></div>
                                    <Show when=move || is_flipped.get()>
                                        <div class="back" inner_html=back_html.clone()></div>
                                    </Show>
                                </div>
                            </div>

                            <div class="review-actions">
                                <Show
                                    when=move || !is_flipped.get()
                                    fallback=move || view! {
                                        <div class="answer-buttons">
                                            <button
                                                class="btn btn-again"
                                                on:click=move |_| submit_rating("again")
                                                disabled=is_loading.get()
                                            >
                                                "Again"
                                                <span class="key-hint">"1 / k"</span>
                                            </button>
                                            <button
                                                class="btn btn-good"
                                                on:click=move |_| submit_rating("good")
                                                disabled=is_loading.get()
                                            >
                                                "Good"
                                                <span class="key-hint">"2 / j / ⎵"</span>
                                            </button>
                                            <button
                                                class="btn btn-easy"
                                                on:click=move |_| submit_rating("easy")
                                                disabled=is_loading.get()
                                            >
                                                "Easy"
                                                <span class="key-hint">"3 / l"</span>
                                            </button>
                                        </div>
                                    }
                                >
                                    <button
                                        class="btn btn-flip"
                                        on:click=move |_| flip_card()
                                        disabled=is_loading.get()
                                    >
                                        "Show Answer"
                                        <span class="key-hint">"Space / j"</span>
                                    </button>
                                </Show>
                            </div>
                        }.into_any()
                    } else {
                        view! { <div class="loading">"No cards available"</div> }.into_any()
                    }
                }}
            </section>

            <footer class="review-footer">
                <span class="keyboard-help">"Keys: Space (flip/Good) · 1/k (Again) · 2/j (Good) · 3/l (Easy)"</span>
            </footer>
        </div>
    }
}

/// Helper struct for deck_id argument
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DeckIdArg {
    deck_id: String,
}

/// Helper struct for submit_review arguments
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SubmitReviewArgs {
    card_id: String,
    rating: String,
    response_time_ms: Option<u32>,
}

/// Get current time in milliseconds
fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0)
}

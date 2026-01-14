//! Stats page - progress visualization

use crate::invoke::invoke_no_args;
use crate::types::Progress;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

/// Stats page showing learning progress
#[component]
pub fn StatsPage() -> impl IntoView {
    let (progress, set_progress) = signal(Option::<Progress>::None);
    let (loading, set_loading) = signal(true);
    let (error, set_error) = signal(Option::<String>::None);

    // Load progress on mount
    spawn_local(async move {
        match invoke_no_args::<Progress>("get_progress").await {
            Ok(p) => set_progress.set(Some(p)),
            Err(e) => set_error.set(Some(e)),
        }
        set_loading.set(false);
    });

    view! {
        <div class="stats-page">
            <header class="header">
                <a href="/" class="back-link">"← Back"</a>
                <h1>"Progress"</h1>
            </header>

            <section class="stats-content">
                {move || {
                    if loading.get() {
                        view! { <p class="loading">"Loading stats..."</p> }.into_any()
                    } else if let Some(e) = error.get() {
                        view! { <p class="text-error">"Error: " {e}</p> }.into_any()
                    } else if let Some(p) = progress.get() {
                        view! { <ProgressDisplay progress=p /> }.into_any()
                    } else {
                        view! { <p>"No data available"</p> }.into_any()
                    }
                }}
            </section>
        </div>
    }
}

/// Format seconds into human-readable time
fn format_time(seconds: u64) -> String {
    if seconds < 60 {
        format!("{} seconds", seconds)
    } else if seconds < 3600 {
        let mins = seconds / 60;
        format!("{} minute{}", mins, if mins == 1 { "" } else { "s" })
    } else {
        let hours = seconds / 3600;
        let mins = (seconds % 3600) / 60;
        if mins > 0 {
            format!(
                "{} hour{}, {} min",
                hours,
                if hours == 1 { "" } else { "s" },
                mins
            )
        } else {
            format!("{} hour{}", hours, if hours == 1 { "" } else { "s" })
        }
    }
}

/// Progress display component
#[component]
fn ProgressDisplay(progress: Progress) -> impl IntoView {
    let retention_display = progress
        .retention_rate_30d
        .map(|r| format!("{:.0}%", r * 100.0));
    let time_display = format_time(progress.total_time_seconds);

    view! {
        <div class="progress-grid">
            // Streak card
            <div class="stat-card streak-card">
                <div class="stat-icon">"🔥"</div>
                <div class="stat-value">{progress.streak_days}</div>
                <div class="stat-label">"day streak"</div>
            </div>

            // Total cards
            <div class="stat-card">
                <div class="stat-value">{progress.total_cards}</div>
                <div class="stat-label">"total cards"</div>
            </div>

            // Total reviews
            <div class="stat-card">
                <div class="stat-value">{progress.total_reviews}</div>
                <div class="stat-label">"reviews completed"</div>
            </div>

            // Time invested
            <div class="stat-card">
                <div class="stat-value">{time_display}</div>
                <div class="stat-label">"time invested"</div>
            </div>

            // Retention rate
            {retention_display.map(|r| view! {
                <div class="stat-card">
                    <div class="stat-value">{r}</div>
                    <div class="stat-label">"30-day retention"</div>
                </div>
            })}
        </div>

        // Card breakdown
        <div class="card-breakdown">
            <h2>"Card States"</h2>
            <div class="breakdown-bars">
                <BreakdownBar
                    label="New"
                    count=progress.cards_new
                    total=progress.total_cards
                    class_name="bar-new"
                />
                <BreakdownBar
                    label="Learning"
                    count=progress.cards_learning
                    total=progress.total_cards
                    class_name="bar-learning"
                />
                <BreakdownBar
                    label="Review"
                    count=progress.cards_review
                    total=progress.total_cards
                    class_name="bar-review"
                />
                <BreakdownBar
                    label="Mature"
                    count=progress.cards_mature
                    total=progress.total_cards
                    class_name="bar-mature"
                />
            </div>
        </div>
    }
}

/// Single breakdown bar
#[component]
fn BreakdownBar(
    label: &'static str,
    count: u32,
    total: u32,
    class_name: &'static str,
) -> impl IntoView {
    let percentage = if total > 0 {
        (count as f32 / total as f32) * 100.0
    } else {
        0.0
    };
    let width_style = format!("width: {}%", percentage);

    view! {
        <div class="breakdown-row">
            <span class="breakdown-label">{label}</span>
            <div class="breakdown-bar-container">
                <div class=format!("breakdown-bar {}", class_name) style=width_style></div>
            </div>
            <span class="breakdown-count">{count}</span>
        </div>
    }
}

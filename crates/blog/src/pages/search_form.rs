use maud::{Html, html};

use crate::db::Feed;

pub(super) fn search_form(feed: Feed, raw_query: &str, available_tags: &[String]) -> Html {
    html! {
        form class="search-form" action=(feed.path()) method="get" role="search" {
            div class="search-row" {
                label class="sr-only" for="search-input" { "記事を検索" }
                input
                    id="search-input"
                    class="control search-input"
                    type="search"
                    name="q"
                    value=(raw_query)
                    maxlength="300"
                    placeholder="検索（例: dog (#cat OR #pet) since:2026-01-01 -bird）";
                button type="submit" class="btn btn-primary btn-lg" { "検索" }
            }
            details class="search-filters" {
                summary { "高度な検索" }
                blog-query-builder class="qb-panel" {
                    div class="qb-grid" {
                        ({
                            keyword_field(
                                "all",
                                "すべてのキーワードを含む（AND）",
                                "dog cat",
                                "例: dog cat · 「dog」と「cat」の両方を含む",
                            )
                        })
                        ({
                            keyword_field(
                                "phrase",
                                "完全一致するフレーズ",
                                "happy hour",
                                "例: happy hour · 「happy hour」というキーワード全体を含む",
                            )
                        })
                        ({
                            keyword_field(
                                "any",
                                "いずれかのキーワードを含む（OR）",
                                "dog cat",
                                "例: dog cat · 「dog」と「cat」のどちらか（または両方）を含む",
                            )
                        })
                        ({
                            keyword_field(
                                "not",
                                "含めないキーワード（-）",
                                "dog cat",
                                "例: dog cat · 「dog」と「cat」を含まない",
                            )
                        })
                    }
                    div class="qb-grid qb-tag-grid" {
                        ({
                            tag_group(
                                "すべてのタグを含む（AND）",
                                "all",
                                "#dog",
                                "例: #dog #cat · #dog と #cat の両方を含む",
                            )
                        })
                        ({
                            tag_group(
                                "いずれかのタグを含む（OR）",
                                "any",
                                "#dog",
                                "例: #dog #cat · #dog と #cat のどちらかを含む",
                            )
                        })
                        ({
                            tag_group(
                                "含めないタグ（-）",
                                "not",
                                "#dog",
                                "例: #dog #cat · #dog と #cat を含まない",
                            )
                        })
                    }
                    @if !available_tags.is_empty() {
                        datalist id="blog-tags" {
                            @for tag in available_tags {
                                option value=(tag) {}
                            }
                        }
                    }
                    div class="qb-grid qb-dates" {
                        ({
                            date_field(
                                "開始日（since）",
                                "since",
                                "開始日をカレンダーから選択",
                            )
                        })
                        ({
                            date_field(
                                "終了日（until）",
                                "until",
                                "終了日をカレンダーから選択",
                            )
                        })
                    }
                    div class="qb-actions" {
                        button type="button" class="btn btn-secondary" data-qb-action="reset" {
                            "リセット"
                        }
                        button type="submit" class="btn btn-primary" { "この条件で検索" }
                    }
                }
            }
        }
    }
}

fn keyword_field(name: &str, label: &str, placeholder: &str, hint: &str) -> Html {
    let input_id = format!("qb-{name}");
    html! {
        div class="qb-field" {
            label for=(input_id) { (label) }
            input id=(input_id) class="control" type="text" data-qb=(name) placeholder=(placeholder);
            p class="qb-hint" { (hint) }
        }
    }
}

fn tag_group(label: &str, group: &str, placeholder: &str, hint: &str) -> Html {
    let input_id = format!("qb-tag-{group}");
    html! {
        div class="qb-field" {
            label for=(input_id) { (label) }
            div class="qb-tag-row" {
                input
                    id=(input_id)
                    class="control"
                    type="text"
                    data-qb-tag-input=(group)
                    list="blog-tags"
                    maxlength="64"
                    placeholder=(placeholder);
                button type="button" class="btn btn-secondary" data-qb-add-tag=(group) { "追加" }
            }
            p class="qb-hint" { (hint) }
            div class="tag-list qb-tags" data-tag-group=(group) {}
        }
    }
}

fn date_field(label: &str, name: &str, toggle_label: &str) -> Html {
    let input_id = format!("qb-{name}");
    html! {
        div class="qb-field" {
            label for=(input_id) { (label) }
            blog-date-picker class="dp-field" {
                input
                    id=(input_id)
                    class="control"
                    type="text"
                    inputmode="numeric"
                    maxlength="10"
                    data-qb=(name)
                    placeholder="YYYY-MM-DD";
                button
                    type="button"
                    class="btn btn-secondary btn-icon dp-toggle"
                    data-dp-toggle=""
                    aria-haspopup="dialog"
                    aria-expanded="false"
                {
                    ({
                        Html::from_already_escaped_const(
                            "<svg width=\"15\" height=\"15\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect x=\"3\" y=\"4\" width=\"18\" height=\"18\" rx=\"2\"/><line x1=\"16\" y1=\"2\" x2=\"16\" y2=\"6\"/><line x1=\"8\" y1=\"2\" x2=\"8\" y2=\"6\"/><line x1=\"3\" y1=\"10\" x2=\"21\" y2=\"10\"/></svg>",
                        )
                    })
                    span class="sr-only" { (toggle_label) }
                }
            }
        }
    }
}

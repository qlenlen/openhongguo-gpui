use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Entity, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};

use crate::bridge::OhgBridge;
use crate::images;
use crate::models::{
    Danmaku, Episode, HotSearch, Series, SeriesSummary, ShortRanking, format_count, format_ms,
};
use crate::player;
use crate::state::LocalState;
use crate::theme::Theme;
use crate::ui::text_input::{TextInput, TextInputEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
enum NavTab {
    Discover,
    Search,
    Rank,
    Favorites,
    History,
    Settings,
    Detail(String),
}

const DISCOVER_CHANNELS: &[(&str, &str)] = &[
    ("", "推荐"),
    ("短剧", "短剧"),
    ("漫剧", "漫剧"),
    ("电影", "电影"),
    ("经典", "经典"),
];

const SEARCH_FILTERS: &[(&str, &str)] = &[
    ("", "全部"),
    ("content_type_short_play", "真人剧"),
    ("content_type_dynamic_comic", "漫剧"),
    ("content_type_ai_dynamic_comic", "AI剧"),
    ("content_type_long_video", "影视剧"),
];

const QUALITY_OPTIONS: &[(&str, &str)] = &[
    ("", "自动最高"),
    ("1080p", "1080p"),
    ("720p", "720p"),
    ("540p", "540p"),
];

const PLAYER_OPTIONS: &[(&str, &str)] = &[
    ("", "自动检测"),
    ("mpv", "mpv"),
    ("ffplay", "ffplay"),
    ("iina", "IINA"),
    ("vlc", "VLC"),
];

pub struct HongguoApp {
    bridge: OhgBridge,
    local_state: LocalState,
    active_tab: NavTab,
    previous_tab: NavTab,

    search_input: Entity<TextInput>,
    search_query: String,
    search_filter: String,
    search_results: Vec<SeriesSummary>,
    search_cursor: String,
    search_has_more: bool,
    hot_search: Option<HotSearch>,

    discover_channel: String,
    discover_items: Vec<SeriesSummary>,
    discover_cursor: String,
    discover_has_more: bool,

    ranking: Option<ShortRanking>,
    rank_content: String,
    rank_board: String,

    detail_series: Option<Series>,
    detail_episodes: Vec<Episode>,
    detail_recommends: Vec<SeriesSummary>,
    detail_danmaku: Vec<Danmaku>,
    selected_episode_id: Option<String>,

    cover_cache: HashMap<String, PathBuf>,
    cover_inflight: HashSet<String>,

    loading: bool,
    status_message: Option<String>,
    error_message: Option<String>,
}

impl HongguoApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| TextInput::new("搜索短剧、漫剧、演员，按回车搜索...", cx));
        cx.subscribe(&search_input, |this, _input, event: &TextInputEvent, cx| {
            if let TextInputEvent::Submit(query) = event {
                let q = query.trim().to_string();
                if !q.is_empty() {
                    this.run_search(q, true, cx);
                }
            }
        })
        .detach();

        let mut app = Self {
            bridge: OhgBridge::new(),
            local_state: LocalState::load(),
            active_tab: NavTab::Discover,
            previous_tab: NavTab::Discover,
            search_input,
            search_query: String::new(),
            search_filter: String::new(),
            search_results: Vec::new(),
            search_cursor: String::new(),
            search_has_more: false,
            hot_search: None,
            discover_channel: String::new(),
            discover_items: Vec::new(),
            discover_cursor: String::new(),
            discover_has_more: false,
            ranking: None,
            rank_content: String::new(),
            rank_board: String::new(),
            detail_series: None,
            detail_episodes: Vec::new(),
            detail_recommends: Vec::new(),
            detail_danmaku: Vec::new(),
            selected_episode_id: None,
            cover_cache: HashMap::new(),
            cover_inflight: HashSet::new(),
            loading: false,
            status_message: Some("正在连接 openhongguo 匿名设备...".into()),
            error_message: None,
        };

        app.load_discover(true, cx);
        app
    }

    fn ensure_covers_loaded(&mut self, urls: Vec<String>, cx: &mut Context<Self>) {
        let mut to_fetch = Vec::new();
        for url in urls {
            let trimmed = url.trim().to_string();
            if trimmed.is_empty()
                || self.cover_cache.contains_key(&trimmed)
                || self.cover_inflight.contains(&trimmed)
            {
                continue;
            }
            let cached = images::cached_path_for(&trimmed);
            if cached.is_file() {
                self.cover_cache.insert(trimmed, cached);
                continue;
            }
            self.cover_inflight.insert(trimmed.clone());
            to_fetch.push(trimmed);
        }

        for url in to_fetch.into_iter().take(24) {
            cx.spawn(async move |this, cx| {
                let url_for_bg = url.clone();
                let fetched = cx
                    .background_spawn(async move { images::fetch_cover_to_cache(&url_for_bg) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.cover_inflight.remove(&url);
                    if let Some(path) = fetched {
                        this.cover_cache.insert(url, path);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    fn load_discover(&mut self, reset: bool, cx: &mut Context<Self>) {
        if reset {
            self.discover_items.clear();
            self.discover_cursor.clear();
        }
        self.loading = true;
        self.error_message = None;
        cx.notify();

        let bridge = self.bridge.clone();
        let channel = self.discover_channel.clone();
        let cursor = self.discover_cursor.clone();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { bridge.discover(&channel, &cursor) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(page) => {
                        let urls: Vec<String> =
                            page.items.iter().map(|i| i.cover_url.clone()).collect();
                        this.discover_items.extend(page.items);
                        this.discover_cursor = page.cursor;
                        this.discover_has_more = page.has_more;
                        this.status_message = Some(format!("已加载 {} 部短剧", this.discover_items.len()));
                        this.ensure_covers_loaded(urls, cx);
                    }
                    Err(e) => {
                        this.error_message = Some(format!("加载发现页失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_hot_search(&mut self, cx: &mut Context<Self>) {
        if self.hot_search.is_some() {
            return;
        }
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { bridge.hot_search() })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(hot) = res {
                    this.hot_search = Some(hot);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn run_search(&mut self, query: String, reset: bool, cx: &mut Context<Self>) {
        self.active_tab = NavTab::Search;
        self.search_query = query.clone();
        if reset {
            self.search_results.clear();
            self.search_cursor.clear();
        }
        self.loading = true;
        self.error_message = None;
        cx.notify();

        let bridge = self.bridge.clone();
        let cursor = self.search_cursor.clone();
        let filters = if self.search_filter.is_empty() {
            Vec::new()
        } else {
            vec![self.search_filter.clone()]
        };

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { bridge.search(&query, &cursor, &filters) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(page) => {
                        let urls: Vec<String> =
                            page.items.iter().map(|i| i.cover_url.clone()).collect();
                        this.search_results.extend(page.items);
                        this.search_cursor = page.cursor;
                        this.search_has_more = page.has_more;
                        this.status_message = Some(format!(
                            "“{}” 共加载 {} 条结果",
                            this.search_query,
                            this.search_results.len()
                        ));
                        this.ensure_covers_loaded(urls, cx);
                    }
                    Err(e) => {
                        this.error_message = Some(format!("搜索失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_ranking(&mut self, content: String, board: String, cx: &mut Context<Self>) {
        self.rank_content = content.clone();
        self.rank_board = board.clone();
        self.loading = true;
        self.error_message = None;
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { bridge.short_rank(&content, &board, "") })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(r) => {
                        let urls: Vec<String> = r
                            .items
                            .iter()
                            .map(|i| {
                                if !i.cover_url.is_empty() {
                                    i.cover_url.clone()
                                } else {
                                    i.avatar_url.clone()
                                }
                            })
                            .collect();
                        this.rank_content = r.content.clone();
                        this.rank_board = r.board.clone();
                        this.ranking = Some(r);
                        this.status_message = Some("排行榜已更新".into());
                        this.ensure_covers_loaded(urls, cx);
                    }
                    Err(e) => {
                        this.error_message = Some(format!("加载排行榜失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_detail(&mut self, series_id: String, cx: &mut Context<Self>) {
        if !matches!(self.active_tab, NavTab::Detail(_)) {
            self.previous_tab = self.active_tab.clone();
        }
        self.active_tab = NavTab::Detail(series_id.clone());
        self.detail_series = None;
        self.detail_episodes.clear();
        self.detail_recommends.clear();
        self.detail_danmaku.clear();
        self.selected_episode_id = None;
        self.loading = true;
        self.error_message = None;
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let sid = series_id.clone();
            let res = cx
                .background_spawn(async move {
                    let series = bridge.get_series(&sid)?;
                    let episodes = bridge.list_episodes(&sid, "")?;
                    let recommends = bridge.series_recommend(&sid).ok();
                    Ok::<_, anyhow::Error>((series, episodes.items, recommends))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok((series, episodes, recommends)) => {
                        let mut urls = vec![series.cover_url.clone()];
                        let rec_items = recommends.map(|r| r.items).unwrap_or_default();
                        for r in &rec_items {
                            urls.push(r.cover_url.clone());
                        }
                        this.status_message =
                            Some(format!("《{}》共 {} 集", series.title, episodes.len()));
                        this.detail_series = Some(series);
                        this.detail_episodes = episodes;
                        this.detail_recommends = rec_items;
                        this.ensure_covers_loaded(urls, cx);
                    }
                    Err(e) => {
                        this.error_message = Some(format!("加载短剧详情失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn play_episode(&mut self, ep: Episode, cx: &mut Context<Self>) {
        let series_title = self
            .detail_series
            .as_ref()
            .map(|s| s.title.clone())
            .unwrap_or_else(|| "红果短剧".into());
        let series_id = self
            .detail_series
            .as_ref()
            .map(|s| s.id.clone())
            .unwrap_or_else(|| ep.series_id.clone());
        let cover_url = self
            .detail_series
            .as_ref()
            .map(|s| s.cover_url.clone())
            .unwrap_or_default();

        self.selected_episode_id = Some(ep.id.clone());
        self.loading = true;
        self.error_message = None;
        self.status_message = Some(format!("正在解析《{series_title}》第 {} 集播放地址...", ep.number));
        cx.notify();

        let bridge = self.bridge.clone();
        let pref_player = self.local_state.preferred_player.clone();
        let pref_quality = self.local_state.preferred_quality.clone();
        let ep_id = ep.id.clone();
        let ep_num = ep.number;
        let media_title = format!("{series_title} - 第{ep_num}集");

        cx.spawn(async move |this, cx| {
            let sid_for_bg = series_id.clone();
            let ep_id_for_bg = ep_id.clone();
            let res = cx
                .background_spawn(async move {
                    let pb = bridge.resolve_playback(&ep_id_for_bg)?;
                    let qual = if pref_quality.is_empty() {
                        None
                    } else {
                        Some(pref_quality.as_str())
                    };
                    let msg = player::launch_playback(&pb, &media_title, &pref_player, qual)?;
                    let danmaku = bridge
                        .list_danmaku(&sid_for_bg, &ep_id_for_bg, 0)
                        .map(|p| p.items)
                        .unwrap_or_default();
                    Ok::<_, anyhow::Error>((msg, danmaku))
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok((msg, danmaku)) => {
                        this.local_state.record_history(
                            series_id,
                            series_title,
                            cover_url,
                            ep_id,
                            ep_num,
                        );
                        this.detail_danmaku = danmaku;
                        this.status_message = Some(msg);
                    }
                    Err(e) => {
                        this.error_message = Some(format!("播放失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn reset_device(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        self.error_message = None;
        self.status_message = Some("正在重置匿名设备并重新注册...".into());
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { bridge.reset_device() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(()) => {
                        this.status_message = Some("匿名设备已重置成功".into());
                    }
                    Err(e) => {
                        this.error_message = Some(format!("重置设备失败：{e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let nav_items = [
            (NavTab::Discover, "发现"),
            (NavTab::Search, "搜索与热榜"),
            (NavTab::Rank, "排行榜"),
            (NavTab::Favorites, "我的收藏"),
            (NavTab::History, "观看历史"),
            (NavTab::Settings, "设置"),
        ];

        let detected = player::detect_available_players();
        let player_hint = if detected.is_empty() {
            "未检测到播放器".to_string()
        } else {
            let names: Vec<&str> = detected.iter().map(|p| p.label()).collect();
            format!("播放器: {}", names.join(" / "))
        };

        div()
            .flex()
            .flex_col()
            .justify_between()
            .w(px(210.0))
            .h_full()
            .bg(Theme::bg_sidebar())
            .border_r_1()
            .border_color(Theme::border())
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pb_4()
                            .mb_2()
                            .border_b_1()
                            .border_color(Theme::border())
                            .child(
                                div()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .rounded_full()
                                    .bg(Theme::accent()),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(Theme::text_primary())
                                    .child("红果短剧 GPUI"),
                            ),
                    )
                    .children(nav_items.into_iter().enumerate().map(|(idx, (tab, label))| {
                        let is_active = self.active_tab == tab;
                        let target = tab.clone();
                        div()
                            .id(("nav-item", idx))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .text_sm()
                            .bg(if is_active {
                                Theme::accent_soft()
                            } else {
                                Theme::bg_sidebar()
                            })
                            .text_color(if is_active {
                                Theme::accent()
                            } else {
                                Theme::text_secondary()
                            })
                            .hover(|s| s.bg(Theme::bg_surface_hover()).text_color(Theme::text_primary()))
                            .child(label)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.active_tab = target.clone();
                                match target {
                                    NavTab::Discover if this.discover_items.is_empty() => {
                                        this.load_discover(true, cx);
                                    }
                                    NavTab::Search => {
                                        this.load_hot_search(cx);
                                    }
                                    NavTab::Rank if this.ranking.is_none() => {
                                        this.load_ranking(String::new(), String::new(), cx);
                                    }
                                    _ => {}
                                }
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(Theme::border())
                    .child(
                        div()
                            .text_xs()
                            .text_color(Theme::text_muted())
                            .child(player_hint),
                    )
                    .child(
                        div()
                            .id("reset-device-btn")
                            .px_3()
                            .py_1p5()
                            .rounded_md()
                            .bg(Theme::bg_surface())
                            .border_1()
                            .border_color(Theme::border())
                            .text_xs()
                            .text_color(Theme::text_secondary())
                            .cursor_pointer()
                            .hover(|s| s.bg(Theme::bg_surface_hover()).text_color(Theme::text_primary()))
                            .child("重置匿名设备")
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.reset_device(cx);
                            })),
                    ),
            )
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .py_3()
            .bg(Theme::bg_base())
            .border_b_1()
            .border_color(Theme::border())
            .child(div().flex_1().max_w(px(480.0)).child(self.search_input.clone()))
            .child(
                div()
                    .id("search-submit-btn")
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(Theme::accent())
                    .hover(|s| s.bg(Theme::accent_hover()))
                    .text_sm()
                    .text_color(Theme::text_primary())
                    .cursor_pointer()
                    .child("搜索")
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        let q = this.search_input.read(cx).text().trim().to_string();
                        if !q.is_empty() {
                            this.run_search(q, true, cx);
                        } else {
                            this.active_tab = NavTab::Search;
                            this.load_hot_search(cx);
                            cx.notify();
                        }
                    })),
            )
            .child(
                div()
                    .id("refresh-btn")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .hover(|s| s.bg(Theme::bg_surface_hover()))
                    .text_sm()
                    .text_color(Theme::text_secondary())
                    .cursor_pointer()
                    .child(if self.loading { "加载中..." } else { "刷新" })
                    .on_click(cx.listener(|this, _ev, _window, cx| match this.active_tab.clone() {
                        NavTab::Discover => this.load_discover(true, cx),
                        NavTab::Search if !this.search_query.is_empty() => {
                            let q = this.search_query.clone();
                            this.run_search(q, true, cx);
                        }
                        NavTab::Rank => {
                            let c = this.rank_content.clone();
                            let b = this.rank_board.clone();
                            this.load_ranking(c, b, cx);
                        }
                        NavTab::Detail(sid) => this.open_detail(sid, cx),
                        _ => {}
                    })),
            )
    }

    fn render_cover_box(&self, url: &str, width: f32, height: f32) -> AnyElement {
        if let Some(path) = self.cover_cache.get(url) {
            img(path.clone())
                .w(px(width))
                .h(px(height))
                .object_fit(ObjectFit::Cover)
                .rounded_md()
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(width))
                .h(px(height))
                .rounded_md()
                .bg(Theme::bg_elevated())
                .text_xs()
                .text_color(Theme::text_muted())
                .child("封面")
                .into_any_element()
        }
    }

    fn render_series_card(
        &self,
        idx: usize,
        item: &SeriesSummary,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sid = item.id.clone();
        let summary_for_fav = item.clone();
        let is_fav = self.local_state.is_favorite(&item.id);
        let ep_badge = if item.episode_count > 0 {
            format!("共 {} 集", item.episode_count)
        } else if !item.category.is_empty() {
            item.category.clone()
        } else {
            "短剧".to_string()
        };

        div()
            .id(("series-card", idx))
            .flex()
            .flex_col()
            .w(px(190.0))
            .rounded_lg()
            .bg(Theme::bg_surface())
            .border_1()
            .border_color(Theme::border())
            .hover(|s| s.bg(Theme::bg_surface_hover()).border_color(Theme::accent()))
            .overflow_hidden()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.open_detail(sid.clone(), cx);
            }))
            .child(self.render_cover_box(&item.cover_url, 190.0, 248.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .truncate()
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .child(ep_badge),
                            )
                            .child(
                                div()
                                    .id(("fav-toggle", idx))
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .text_xs()
                                    .bg(if is_fav {
                                        Theme::accent_soft()
                                    } else {
                                        Theme::bg_elevated()
                                    })
                                    .text_color(if is_fav {
                                        Theme::accent()
                                    } else {
                                        Theme::text_secondary()
                                    })
                                    .child(if is_fav { "已收藏" } else { "收藏" })
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.local_state.toggle_favorite(summary_for_fav.clone());
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_discover(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .children(DISCOVER_CHANNELS.iter().enumerate().map(|(i, (key, label))| {
                        let active = self.discover_channel == *key;
                        let key_str = (*key).to_string();
                        div()
                            .id(("channel-pill", i))
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .text_sm()
                            .cursor_pointer()
                            .bg(if active {
                                Theme::accent()
                            } else {
                                Theme::bg_surface()
                            })
                            .text_color(if active {
                                Theme::text_primary()
                            } else {
                                Theme::text_secondary()
                            })
                            .child(*label)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.discover_channel = key_str.clone();
                                this.load_discover(true, cx);
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .children(
                        self.discover_items
                            .iter()
                            .enumerate()
                            .map(|(idx, item)| self.render_series_card(idx, item, cx)),
                    ),
            )
            .when(self.discover_has_more, |el| {
                el.child(
                    div()
                        .id("discover-load-more")
                        .self_center()
                        .mt_2()
                        .px_5()
                        .py_2()
                        .rounded_md()
                        .bg(Theme::bg_surface())
                        .border_1()
                        .border_color(Theme::border())
                        .hover(|s| s.bg(Theme::bg_surface_hover()))
                        .text_sm()
                        .text_color(Theme::text_primary())
                        .cursor_pointer()
                        .child("加载更多")
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.load_discover(false, cx);
                        })),
                )
            })
            .into_any_element()
    }

    fn render_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut root = div().flex().flex_col().gap_4().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_wrap()
                .children(SEARCH_FILTERS.iter().enumerate().map(|(i, (val, label))| {
                    let active = self.search_filter == *val;
                    let filter_val = (*val).to_string();
                    div()
                        .id(("search-filter", i))
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .text_xs()
                        .cursor_pointer()
                        .bg(if active {
                            Theme::accent()
                        } else {
                            Theme::bg_surface()
                        })
                        .text_color(if active {
                            Theme::text_primary()
                        } else {
                            Theme::text_secondary()
                        })
                        .child(*label)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.search_filter = filter_val.clone();
                            if !this.search_query.is_empty() {
                                let q = this.search_query.clone();
                                this.run_search(q, true, cx);
                            } else {
                                cx.notify();
                            }
                        }))
                })),
        );

        if self.search_results.is_empty() {
            if let Some(ref hot) = self.hot_search {
                if !hot.guesses.is_empty() {
                    root = root.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_secondary())
                                    .child("猜你想搜"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .children(hot.guesses.iter().enumerate().map(|(i, g)| {
                                        let title = g.title.clone();
                                        let sid = g.series_id.clone();
                                        div()
                                            .id(("hot-guess", i))
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .bg(Theme::bg_surface())
                                            .hover(|s| s.bg(Theme::bg_surface_hover()))
                                            .text_xs()
                                            .text_color(Theme::text_primary())
                                            .cursor_pointer()
                                            .child(title.clone())
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                if !sid.is_empty() {
                                                    this.open_detail(sid.clone(), cx);
                                                } else {
                                                    this.search_input.update(cx, |inp, cx| {
                                                        inp.set_text(title.clone(), cx);
                                                    });
                                                    this.run_search(title.clone(), true, cx);
                                                }
                                            }))
                                    })),
                            ),
                    );
                }

                for (bi, board) in hot.boards.iter().take(2).enumerate() {
                    root = root.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .rounded_lg()
                            .bg(Theme::bg_surface())
                            .border_1()
                            .border_color(Theme::border())
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(Theme::gold())
                                    .child(board.name.clone()),
                            )
                            .children(board.items.iter().take(10).enumerate().map(|(ii, it)| {
                                let sid = it.series_id.clone();
                                let title = it.title.clone();
                                div()
                                    .id(("hot-board-item", bi * 100 + ii))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_md()
                                    .hover(|s| s.bg(Theme::bg_surface_hover()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if !sid.is_empty() {
                                            this.open_detail(sid.clone(), cx);
                                        } else {
                                            this.run_search(title.clone(), true, cx);
                                        }
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .w(px(20.0))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(if ii < 3 {
                                                        Theme::accent()
                                                    } else {
                                                        Theme::text_muted()
                                                    })
                                                    .child(format!("{}", ii + 1)),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(Theme::text_primary())
                                                    .child(it.title.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(Theme::text_muted())
                                            .child(if !it.search_score.is_empty() {
                                                it.search_score.clone()
                                            } else {
                                                it.heat.clone()
                                            }),
                                    )
                            })),
                    );
                }
            } else {
                root = root.child(
                    div()
                        .text_sm()
                        .text_color(Theme::text_muted())
                        .child("在顶部输入框键入关键词后按回车搜索，或等待热搜榜加载..."),
                );
            }
        } else {
            root = root
                .child(
                    div().flex().flex_wrap().gap_4().children(
                        self.search_results
                            .iter()
                            .enumerate()
                            .map(|(idx, item)| self.render_series_card(10_000 + idx, item, cx)),
                    ),
                )
                .when(self.search_has_more, |el| {
                    el.child(
                        div()
                            .id("search-load-more")
                            .self_center()
                            .mt_2()
                            .px_5()
                            .py_2()
                            .rounded_md()
                            .bg(Theme::bg_surface())
                            .border_1()
                            .border_color(Theme::border())
                            .text_sm()
                            .text_color(Theme::text_primary())
                            .cursor_pointer()
                            .child("加载更多搜索结果")
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let q = this.search_query.clone();
                                this.run_search(q, false, cx);
                            })),
                    )
                });
        }

        root.into_any_element()
    }

    fn render_ranking(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(ref rank) = self.ranking else {
            return div()
                .text_sm()
                .text_color(Theme::text_muted())
                .child("正在加载排行榜...")
                .into_any_element();
        };

        let active_boards: Vec<_> = rank
            .contents
            .iter()
            .find(|c| c.id == self.rank_content || c.selected)
            .map(|c| c.boards.clone())
            .unwrap_or_default();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(rank.contents.iter().enumerate().map(|(i, c)| {
                        let selected = c.id == self.rank_content;
                        let cid = c.id.clone();
                        div()
                            .id(("rank-content", i))
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .text_sm()
                            .cursor_pointer()
                            .bg(if selected {
                                Theme::accent()
                            } else {
                                Theme::bg_surface()
                            })
                            .text_color(if selected {
                                Theme::text_primary()
                            } else {
                                Theme::text_secondary()
                            })
                            .child(c.name.clone())
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.load_ranking(cid.clone(), String::new(), cx);
                            }))
                    })),
            )
            .when(!active_boards.is_empty(), |el| {
                el.child(
                    div().flex().flex_wrap().gap_2().children(
                        active_boards.iter().enumerate().map(|(i, b)| {
                            let selected = b.id == self.rank_board;
                            let cid = self.rank_content.clone();
                            let bid = b.id.clone();
                            div()
                                .id(("rank-board", i))
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .text_xs()
                                .cursor_pointer()
                                .bg(if selected {
                                    Theme::accent_soft()
                                } else {
                                    Theme::bg_elevated()
                                })
                                .text_color(if selected {
                                    Theme::accent()
                                } else {
                                    Theme::text_secondary()
                                })
                                .child(b.name.clone())
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.load_ranking(cid.clone(), bid.clone(), cx);
                                }))
                        }),
                    ),
                )
            })
            .child(
                div().flex().flex_col().gap_2().children(
                    rank.items.iter().enumerate().map(|(idx, item)| {
                        let sid = item.series_id.clone();
                        let display_title = if !item.title.is_empty() {
                            item.title.clone()
                        } else {
                            item.actor.clone()
                        };
                        let cover = if !item.cover_url.is_empty() {
                            &item.cover_url
                        } else {
                            &item.avatar_url
                        };
                        let pos = if item.position > 0 {
                            item.position
                        } else {
                            (idx + 1) as i32
                        };

                        div()
                            .id(("rank-row", idx))
                            .flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded_lg()
                            .bg(Theme::bg_surface())
                            .border_1()
                            .border_color(Theme::border())
                            .hover(|s| s.bg(Theme::bg_surface_hover()))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if !sid.is_empty() {
                                    this.open_detail(sid.clone(), cx);
                                }
                            }))
                            .child(
                                div()
                                    .w(px(28.0))
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(match pos {
                                        1 => Theme::gold(),
                                        2 | 3 => Theme::accent(),
                                        _ => Theme::text_muted(),
                                    })
                                    .child(format!("{pos}")),
                            )
                            .child(self.render_cover_box(cover, 52.0, 70.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(Theme::text_primary())
                                            .child(display_title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(Theme::text_secondary())
                                            .child(if !item.intro.is_empty() {
                                                item.intro.clone()
                                            } else if item.episode_count > 0 {
                                                format!("共 {} 集", item.episode_count)
                                            } else {
                                                String::new()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::gold())
                                    .child(item.score.clone()),
                            )
                    }),
                ),
            )
            .into_any_element()
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(ref series) = self.detail_series else {
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .id("detail-back-loading")
                        .w(px(90.0))
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(Theme::bg_surface())
                        .text_sm()
                        .text_color(Theme::text_secondary())
                        .cursor_pointer()
                        .child("← 返回")
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.active_tab = this.previous_tab.clone();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(Theme::text_muted())
                        .child("正在加载短剧详情与分集列表..."),
                )
                .into_any_element();
        };

        let is_fav = self.local_state.is_favorite(&series.id);
        let summary_for_fav = series.to_summary();
        let first_ep = self.detail_episodes.first().cloned();

        let mut meta_parts = Vec::new();
        if series.heat > 0 {
            meta_parts.push(format!("热度 {}", format_count(series.heat)));
        }
        if series.play_count > 0 {
            meta_parts.push(format!("播放 {}", format_count(series.play_count)));
        }
        if series.follow_count > 0 {
            meta_parts.push(format!("追剧 {}", format_count(series.follow_count)));
        }
        if !series.right_text.is_empty() {
            meta_parts.push(series.right_text.clone());
        } else if !self.detail_episodes.is_empty() {
            meta_parts.push(format!("共 {} 集", self.detail_episodes.len()));
        }

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .id("detail-back-btn")
                    .w(px(90.0))
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .hover(|s| s.bg(Theme::bg_surface_hover()))
                    .text_sm()
                    .text_color(Theme::text_secondary())
                    .cursor_pointer()
                    .child("← 返回")
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.active_tab = this.previous_tab.clone();
                        cx.notify();
                    })),
            )
            // Hero 头部信息
            .child(
                div()
                    .flex()
                    .gap_5()
                    .p_5()
                    .rounded_xl()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .child(self.render_cover_box(&series.cover_url, 150.0, 200.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(Theme::text_primary())
                                    .child(series.title.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::gold())
                                    .child(meta_parts.join("  ·  ")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(Theme::text_secondary())
                                    .child(if series.description.is_empty() {
                                        "暂无简介".to_string()
                                    } else {
                                        series.description.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .pt_2()
                                    .when_some(first_ep, |el, ep| {
                                        el.child(
                                            div()
                                                .id("play-first-ep")
                                                .px_4()
                                                .py_2()
                                                .rounded_md()
                                                .bg(Theme::accent())
                                                .hover(|s| s.bg(Theme::accent_hover()))
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(Theme::text_primary())
                                                .cursor_pointer()
                                                .child("▶ 立即播放第 1 集")
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.play_episode(ep.clone(), cx);
                                                    },
                                                )),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("detail-fav-btn")
                                            .px_4()
                                            .py_2()
                                            .rounded_md()
                                            .bg(if is_fav {
                                                Theme::accent_soft()
                                            } else {
                                                Theme::bg_elevated()
                                            })
                                            .border_1()
                                            .border_color(if is_fav {
                                                Theme::accent()
                                            } else {
                                                Theme::border()
                                            })
                                            .text_sm()
                                            .text_color(if is_fav {
                                                Theme::accent()
                                            } else {
                                                Theme::text_primary()
                                            })
                                            .cursor_pointer()
                                            .child(if is_fav { "★ 已收藏" } else { "☆ 加入收藏" })
                                            .on_click(cx.listener(
                                                move |this, _ev, _window, cx| {
                                                    this.local_state
                                                        .toggle_favorite(summary_for_fav.clone());
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            ),
                    ),
            )
            // 选集网格
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child(format!("选集（共 {} 集，点击立即播放）", self.detail_episodes.len())),
                    )
                    .child(
                        div().flex().flex_wrap().gap_2().children(
                            self.detail_episodes.iter().enumerate().map(|(i, ep)| {
                                let selected = self
                                    .selected_episode_id
                                    .as_deref()
                                    .is_some_and(|id| id == ep.id);
                                let ep_clone = ep.clone();
                                div()
                                    .id(("ep-btn", i))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(64.0))
                                    .h(px(36.0))
                                    .rounded_md()
                                    .border_1()
                                    .border_color(if selected {
                                        Theme::accent()
                                    } else {
                                        Theme::border()
                                    })
                                    .bg(if selected {
                                        Theme::accent_soft()
                                    } else {
                                        Theme::bg_surface()
                                    })
                                    .hover(|s| s.bg(Theme::bg_surface_hover()))
                                    .text_sm()
                                    .text_color(if selected {
                                        Theme::accent()
                                    } else {
                                        Theme::text_primary()
                                    })
                                    .cursor_pointer()
                                    .child(format!("第{}集", ep.number))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.play_episode(ep_clone.clone(), cx);
                                    }))
                            }),
                        ),
                    ),
            )
            // 弹幕预览
            .when(!self.detail_danmaku.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_4()
                        .rounded_lg()
                        .bg(Theme::bg_surface())
                        .border_1()
                        .border_color(Theme::border())
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(Theme::text_primary())
                                .child(format!("本集精选弹幕（{} 条）", self.detail_danmaku.len())),
                        )
                        .children(self.detail_danmaku.iter().take(12).map(|d| {
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .text_xs()
                                .child(
                                    div()
                                        .text_color(Theme::text_muted())
                                        .child(format_ms(d.offset_ms)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_color(Theme::text_secondary())
                                        .child(d.text.clone()),
                                )
                        })),
                )
            })
            // 相关推荐
            .when(!self.detail_recommends.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(Theme::text_primary())
                                .child("相关推荐"),
                        )
                        .child(
                            div().flex().flex_wrap().gap_4().children(
                                self.detail_recommends
                                    .iter()
                                    .take(8)
                                    .enumerate()
                                    .map(|(i, item)| self.render_series_card(20_000 + i, item, cx)),
                            ),
                        ),
                )
            })
            .into_any_element()
    }

    fn render_favorites(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.local_state.favorites.is_empty() {
            return div()
                .text_sm()
                .text_color(Theme::text_muted())
                .child("还没有收藏任何短剧，在发现页或详情页点击「收藏」即可加入。")
                .into_any_element();
        }
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .children(
                self.local_state
                    .favorites
                    .iter()
                    .enumerate()
                    .map(|(idx, item)| self.render_series_card(30_000 + idx, item, cx)),
            )
            .into_any_element()
    }

    fn render_history(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.local_state.history.is_empty() {
            return div()
                .text_sm()
                .text_color(Theme::text_muted())
                .child("暂无观看历史，播放任意一集后会自动记录在这里。")
                .into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(self.local_state.history.iter().enumerate().map(|(i, h)| {
                let sid = h.series_id.clone();
                div()
                    .id(("history-row", i))
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_3()
                    .rounded_lg()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .hover(|s| s.bg(Theme::bg_surface_hover()))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.open_detail(sid.clone(), cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_primary())
                                    .child(h.series_title.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .child(format!("上次看到：第 {} 集", h.episode_number)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(Theme::accent())
                            .child("继续观看 →"),
                    )
            }))
            .into_any_element()
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let storage = LocalState::storage_path().display().to_string();

        div()
            .flex()
            .flex_col()
            .gap_5()
            .max_w(px(640.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded_lg()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("偏好外部播放器"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(PLAYER_OPTIONS.iter().enumerate().map(|(i, (val, label))| {
                                let active = self.local_state.preferred_player == *val;
                                let val_str = (*val).to_string();
                                div()
                                    .id(("player-opt", i))
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .bg(if active {
                                        Theme::accent()
                                    } else {
                                        Theme::bg_elevated()
                                    })
                                    .text_color(Theme::text_primary())
                                    .child(*label)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.local_state.preferred_player = val_str.clone();
                                        this.local_state.save();
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded_lg()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("默认画质偏好"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(QUALITY_OPTIONS.iter().enumerate().map(|(i, (val, label))| {
                                let active = self.local_state.preferred_quality == *val;
                                let val_str = (*val).to_string();
                                div()
                                    .id(("quality-opt", i))
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .bg(if active {
                                        Theme::accent()
                                    } else {
                                        Theme::bg_elevated()
                                    })
                                    .text_color(Theme::text_primary())
                                    .child(*label)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.local_state.preferred_quality = val_str.clone();
                                        this.local_state.save();
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded_lg()
                    .bg(Theme::bg_surface())
                    .border_1()
                    .border_color(Theme::border())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("本地配置与免责声明"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(Theme::text_secondary())
                            .child(format!("本地数据路径：{storage}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(Theme::text_muted())
                            .child("本项目基于 Apache-2.0 开源项目 openhongguo 构建，仅供个人学习与技术研究，严禁用于商业用途或侵犯版权。"),
                    ),
            )
            .into_any_element()
    }
}

impl Render for HongguoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match self.active_tab {
            NavTab::Discover => self.render_discover(cx),
            NavTab::Search => self.render_search(cx),
            NavTab::Rank => self.render_ranking(cx),
            NavTab::Favorites => self.render_favorites(cx),
            NavTab::History => self.render_history(cx),
            NavTab::Settings => self.render_settings(cx),
            NavTab::Detail(_) => self.render_detail(cx),
        };

        div()
            .flex()
            .size_full()
            .bg(Theme::bg_base())
            .text_color(Theme::text_primary())
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .h_full()
                    .overflow_hidden()
                    .child(self.render_topbar(cx))
                    .when_some(self.error_message.clone(), |el, err| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_5()
                                .py_2()
                                .bg(Theme::danger_bg())
                                .text_xs()
                                .text_color(Theme::danger())
                                .child(err)
                                .child(
                                    div()
                                        .id("dismiss-err")
                                        .cursor_pointer()
                                        .child("关闭")
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.error_message = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("main-scroll-area")
                            .flex_1()
                            .overflow_y_scroll()
                            .p_5()
                            .child(content),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .py_1p5()
                            .bg(Theme::bg_sidebar())
                            .border_t_1()
                            .border_color(Theme::border())
                            .text_xs()
                            .text_color(if self.loading {
                                Theme::gold()
                            } else {
                                Theme::success()
                            })
                            .child(SharedString::from(
                                self.status_message
                                    .clone()
                                    .unwrap_or_else(|| "就绪".into()),
                            ))
                            .child(
                                div()
                                    .text_color(Theme::text_muted())
                                    .child("Powered by openhongguo v0.4.2 · GPUI 0.3.0"),
                            ),
                    ),
            )
    }
}

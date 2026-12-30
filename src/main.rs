use gloo_storage::{LocalStorage, Storage};
use leptos::{event_target_value, prelude::*};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const API: &str = "https://faxian.yunzhi.dev/api";

// 版本号来自 src-tauri/tauri.conf.json（build.rs 注入），发版时只需改那一处
const APP_VERSION: &str = env!("APP_VERSION");

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Repo {
    full_name: String,
    html_url: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    language: Option<String>,
    stars: u32,
    #[serde(default)]
    delta: Option<i32>,
    #[serde(default)]
    zh: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Issue {
    title: String,
    html_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Detail {
    zh: Option<String>,
    pain: Option<String>,
    issues: Vec<Issue>,
}

async fn get<T: DeserializeOwned>(url: String) -> Result<T, String> {
    let res = gloo_net::http::Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.ok() {
        return Err(format!("服务器返回 {}", res.status()));
    }
    res.json::<T>().await.map_err(|e| e.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Discover,
    Search,
    Picks,
    Mine,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FeedTab {
    Rising,
    Hot,
    New,
}

fn feed_path(t: FeedTab) -> String {
    match t {
        FeedTab::Rising => format!("{API}/feed?tab=rising"),
        FeedTab::Hot => format!("{API}/feed?tab=hot"),
        FeedTab::New => format!("{API}/feed?tab=new"),
    }
}

// GitHub 语言色点
fn lang_color(l: Option<&str>) -> &'static str {
    match l {
        Some("TypeScript") => "#3178c6",
        Some("JavaScript") => "#f1e05a",
        Some("Python") => "#3572A5",
        Some("Rust") => "#dea584",
        Some("Go") => "#00ADD8",
        Some("Java") => "#b07219",
        Some("C") => "#555555",
        Some("C++") => "#f34b7d",
        Some("C#") => "#178600",
        Some("Swift") => "#F05138",
        Some("Kotlin") => "#A97BFF",
        Some("Dart") => "#00B4AB",
        Some("Ruby") => "#701516",
        Some("PHP") => "#4F5D95",
        Some("Shell") => "#89e051",
        Some("HTML") => "#e34c26",
        Some("CSS") => "#563d7c",
        Some("Vue") => "#41b883",
        Some("Svelte") => "#ff3e00",
        Some("Zig") => "#ec915c",
        Some("Lua") => "#000080",
        Some("Elixir") => "#6e4a7e",
        Some("Haskell") => "#5e5086",
        Some("Scala") => "#c22d40",
        Some("Jupyter Notebook") => "#DA5B0B",
        _ => "#8b949e",
    }
}

fn fmt_stars(n: u32) -> String {
    if n >= 1000 {
        let s = format!("{:.1}", n as f64 / 1000.0);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        format!("{s}k")
    } else {
        n.to_string()
    }
}

fn split_repo(full: &str) -> (String, String) {
    match full.split_once('/') {
        Some((o, n)) => (o.to_string(), n.to_string()),
        None => (String::new(), full.to_string()),
    }
}

fn row(r: Repo, open: RwSignal<Option<Repo>>) -> impl IntoView {
    let picked = r.clone();
    let text = r.zh.or(r.description).unwrap_or_default();
    let (owner, name) = split_repo(&r.full_name);
    let lang = r.language.clone();
    let color = format!("background:{}", lang_color(r.language.as_deref()));
    let stars = fmt_stars(r.stars);
    let up = r.delta.filter(|d| *d > 0).map(|d| format!("↑ +{d} 今日"));
    view! {
        <div class="row" on:click=move |_| open.set(Some(picked.clone()))>
            <div class="rhead"><span class="o">{owner}</span><span class="n">{name}</span></div>
            <p class="desc">{text}</p>
            <div class="meta">
                {move || lang.clone().map(|l| view! { <span class="lg"><span class="dot" style={color.clone()}></span>{l}</span> }.into_any())}
                <span class="st"><span class="ic ic-star"></span>{stars}</span>
                {up.map(|d| view! { <span class="delta">{d}</span> }.into_any())}
            </div>
        </div>
    }
}

fn rows(list: Vec<Repo>, open: RwSignal<Option<Repo>>) -> impl IntoView {
    list.into_iter().map(|r| row(r, open)).collect_view()
}

fn nav(view_tab: RwSignal<Tab>) -> impl IntoView {
    view! {
        <nav class="nav">
            <button class={move || if view_tab.get() == Tab::Discover { "on" } else { "" }} on:click=move |_| view_tab.set(Tab::Discover)>
                <span class="ic ic-graph"></span>"发现"
            </button>
            <button class={move || if view_tab.get() == Tab::Search { "on" } else { "" }} on:click=move |_| view_tab.set(Tab::Search)>
                <span class="ic ic-search"></span>"搜索"
            </button>
            <button class={move || if view_tab.get() == Tab::Picks { "on" } else { "" }} on:click=move |_| view_tab.set(Tab::Picks)>
                <span class="ic ic-star"></span>"精选"
            </button>
            <button class={move || if view_tab.get() == Tab::Mine { "on" } else { "" }} on:click=move |_| view_tab.set(Tab::Mine)>
                <span class="ic ic-person"></span>"我的"
            </button>
        </nav>
    }
}

fn discover(open: RwSignal<Option<Repo>>, feed_tab: RwSignal<FeedTab>, view_tab: RwSignal<Tab>) -> impl IntoView {
    let feed = LocalResource::new(move || {
        let t = feed_tab.get();
        async move { get::<Vec<Repo>>(feed_path(t)).await }
    });
    let goto_search = move |_| view_tab.set(Tab::Search);
    view! {
        <div class="appbar">
            <h1>"发现"</h1>
            <button class="icbtn" title="刷新" on:click=move |_| feed.refetch()>
                <span class="ic ic-refresh"></span>
            </button>
        </div>
        <div class="tabs">
            <button class={move || if feed_tab.get() == FeedTab::Rising { "tab on" } else { "tab" }} on:click=move |_| feed_tab.set(FeedTab::Rising)>"飙升"</button>
            <button class={move || if feed_tab.get() == FeedTab::Hot { "tab on" } else { "tab" }} on:click=move |_| feed_tab.set(FeedTab::Hot)>"热门"</button>
            <button class={move || if feed_tab.get() == FeedTab::New { "tab on" } else { "tab" }} on:click=move |_| feed_tab.set(FeedTab::New)>"最新"</button>
        </div>
        <button class="sfield" on:click=goto_search>
            <span class="ic ic-search"></span>
            "搜索开源项目"
        </button>
        <div class="main">
            {move || match feed.get() {
                None => view! { <p class="status">"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p class="status">{format!("加载失败：{e}。点右上角刷新重试")}</p> }.into_any(),
                Some(Ok(list)) => view! { <div class="list">{rows(list, open)}</div> }.into_any(),
            }}
        </div>
    }
}

fn search_view(open: RwSignal<Option<Repo>>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let submitted = RwSignal::new(String::new());
    let results = LocalResource::new(move || {
        let q = submitted.get();
        async move {
            if q.is_empty() {
                Ok(Vec::new())
            } else {
                let s = q.replace(' ', "+");
                get::<Vec<Repo>>(format!("{API}/search?q={s}")).await
            }
        }
    });
    view! {
        <div class="appbar"><h1>"搜索"</h1></div>
        <form class="sform" on:submit=move |e| {
            e.prevent_default();
            submitted.set(query.get().trim().to_string());
        }>
            <span class="ic ic-search"></span>
            <input
                class="sinput"
                type="search"
                placeholder="搜索开源项目"
                prop:value={query}
                on:input=move |e| query.set(event_target_value(&e))
            />
            <button class="sgo" type="submit">"搜索"</button>
        </form>
        <div class="main">
            {move || {
                if submitted.get().is_empty() {
                    view! { <p class="status">"输入关键词，搜 GitHub 上的开源项目"</p> }.into_any()
                } else {
                    match results.get() {
                        None => view! { <p class="status">"搜索中…"</p> }.into_any(),
                        Some(Err(e)) => view! { <p class="status">{format!("搜索失败：{e}")}</p> }.into_any(),
                        Some(Ok(list)) if list.is_empty() => view! { <p class="status">"没有找到，换个关键词试试"</p> }.into_any(),
                        Some(Ok(list)) => view! { <div class="list">{rows(list, open)}</div> }.into_any(),
                    }
                }
            }}
        </div>
    }
}

fn picks_view(open: RwSignal<Option<Repo>>) -> impl IntoView {
    let picks = LocalResource::new(|| get::<Vec<Repo>>(format!("{API}/feed?tab=pick")));
    view! {
        <div class="appbar">
            <h1>"精选"</h1>
            <button class="icbtn" title="刷新" on:click=move |_| picks.refetch()>
                <span class="ic ic-refresh"></span>
            </button>
        </div>
        <div class="main">
            {move || match picks.get() {
                None => view! { <p class="status">"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p class="status">{format!("加载失败：{e}")}</p> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <p class="status">"精选位还空着，等管理员补内容"</p> }.into_any(),
                Some(Ok(list)) => view! { <div class="list">{rows(list, open)}</div> }.into_any(),
            }}
        </div>
    }
}

fn mine_view(open: RwSignal<Option<Repo>>, favs: RwSignal<Vec<Repo>>) -> impl IntoView {
    view! {
        <div class="appbar"><h1>"我的"</h1></div>
        <div class="main">
            {move || {
                let list = favs.get();
                if list.is_empty() {
                    view! { <p class="status">"还没有收藏。看到好项目，进详情页点右上角 ☆ 收藏"</p> }.into_any()
                } else {
                    view! { <div class="list">{rows(list, open)}</div> }.into_any()
                }
            }}
            <p class="ver">{format!("发现 v{APP_VERSION}")}</p>
        </div>
    }
}

fn detail_page(repo: Repo, open: RwSignal<Option<Repo>>, favs: RwSignal<Vec<Repo>>) -> impl IntoView {
    let url = format!("{API}/detail?repo={}", repo.full_name);
    let detail = LocalResource::new(move || get::<Detail>(url.clone()));
    let name = repo.full_name.clone();
    let is_saved = move || favs.with(|f| f.iter().any(|x| x.full_name == name));
    let item = repo.clone();
    let toggle = move |_| {
        favs.update(|f| {
            let before = f.len();
            f.retain(|x| x.full_name != item.full_name);
            if f.len() == before {
                f.insert(0, item.clone());
            }
            let _ = LocalStorage::set("fav", &*f);
        })
    };
    let is_saved_a = is_saved.clone();
    let toggle_a = toggle.clone();
    let (owner, name2) = split_repo(&repo.full_name);
    let stars = fmt_stars(repo.stars);
    let up = repo.delta.filter(|d| *d > 0).map(|d| format!("+{d}"));
    let lang = repo.language.clone();
    let color = format!("background:{}", lang_color(repo.language.as_deref()));
    view! {
        <div class="dwrap">
            <div class="dtop">
                <button class="icbtn" title="返回" on:click=move |_| open.set(None)>
                    <span class="ic ic-back"></span>
                </button>
                <div class="nm">{owner}<span>" / "</span>{name2}</div>
                <div class="sp"></div>
                <button class={move || if is_saved_a() { "icbtn fav-on" } else { "icbtn" }} title="收藏" on:click=toggle_a>
                    <span class="ic ic-star"></span>
                </button>
            </div>
            <div class="dbody">
                <p class="about">{repo.description.clone()}</p>
                <div class="stats">
                    <div><b>{stars}</b><span>"Stars"</span></div>
                    <div><b>{up.unwrap_or_else(|| "—".into())}</b><span>"今日"</span></div>
                    <div>
                        <b>{move || lang.clone().map(|l| view! { <span class="lg"><span class="dot" style={color.clone()}></span>{l}</span> }.into_any())}</b>
                        <span>"语言"</span>
                    </div>
                </div>
                {move || match detail.get() {
                    None => view! { <div class="sec"><h3>"中文解读"</h3><p>"正在生成中文解读…"</p></div> }.into_any(),
                    Some(Err(e)) => view! { <div class="sec"><h3>"中文解读"</h3><p>{format!("加载失败：{e}")}</p></div> }.into_any(),
                    Some(Ok(d)) => view! {
                        <div class="sec"><h3>"中文解读"</h3><p>{d.zh.clone().unwrap_or_else(|| "暂时没有生成，稍后再试".into())}</p></div>
                        <div class="sec"><h3>"用户痛点"</h3><p>{d.pain.clone().unwrap_or_else(|| "暂无".into())}</p></div>
                        <div class="sec"><h3>"热门 Issue"</h3>
                            {if d.issues.is_empty() {
                                view! { <p>"暂无"</p> }.into_any()
                            } else {
                                view! {
                                    <div class="issues">
                                        {d.issues.into_iter().map(|i| view! { <div class="issue"><span class="dot"></span><a href={i.html_url} target="_blank">{i.title}</a></div> }).collect_view()}
                                    </div>
                                }.into_any()
                            }}
                        </div>
                    }.into_any(),
                }}
                <div class="btns">
                    <button class="btn" on:click=toggle>
                        <span class="ic ic-star"></span>
                        {move || if is_saved() { "已收藏" } else { "收藏" }}
                    </button>
                    <a class="btn prime" href={repo.html_url.clone()} target="_blank">"在 GitHub 打开"</a>
                </div>
            </div>
        </div>
    }
}

#[component]
fn App() -> impl IntoView {
    let view_tab = RwSignal::new(Tab::Discover);
    let feed_tab = RwSignal::new(FeedTab::Rising);
    let favs = RwSignal::new(LocalStorage::get::<Vec<Repo>>("fav").unwrap_or_default());
    let open = RwSignal::new(None::<Repo>);
    view! {
        <div class="app">
            {move || match view_tab.get() {
                Tab::Discover => discover(open, feed_tab, view_tab).into_any(),
                Tab::Search => search_view(open).into_any(),
                Tab::Picks => picks_view(open).into_any(),
                Tab::Mine => mine_view(open, favs).into_any(),
            }}
            {move || open.get().map(|repo| detail_page(repo, open, favs).into_any())}
            {nav(view_tab)}
        </div>
    }
}

fn main() {
    leptos::mount::mount_to_body(App)
}
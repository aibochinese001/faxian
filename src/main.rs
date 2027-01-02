use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const API: &str = "https://faxian.yunzhi.dev/api";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const TABS: [(&str, &str, &str); 5] = [
    ("home", "发现", "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"10\"/><polygon points=\"16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88\"/></svg>"),
    ("pick", "精选", "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><polygon points=\"12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26\"/></svg>"),
    ("search", "搜索", "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"11\" cy=\"11\" r=\"8\"/><line x1=\"21\" y1=\"21\" x2=\"16.65\" y2=\"16.65\"/></svg>"),
    ("fav", "收藏", "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z\"/></svg>"),
    ("me", "我的", "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2\"/><circle cx=\"12\" cy=\"7\" r=\"4\"/></svg>"),
];
const SORTS: [(&str, &str); 3] = [("up", "飙升"), ("hot", "热门"), ("new", "最新")];
const CATS: [(&str, &str); 14] = [("", "全部"), ("ai", "AI"), ("web", "Web"), ("dev", "开发工具"), ("mobile", "移动"), ("data", "数据库"), ("sec", "安全"), ("ops", "自托管"), ("edu", "教育"), ("game", "游戏"), ("shop", "电商"), ("fin", "金融"), ("health", "医疗"), ("design", "设计")];

#[derive(Clone, Serialize, Deserialize)]
struct Repo {
    full_name: String,
    html_url: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    stars: u32,
    #[serde(default)]
    delta: Option<i32>,
    #[serde(default)]
    zh: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Issue {
    title: String,
    html_url: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Detail {
    #[serde(default)]
    zh: Option<String>,
    #[serde(default)]
    readme: Option<String>,
    #[serde(default)]
    readme_url: Option<String>,
    #[serde(default)]
    issues: Vec<Issue>,
    #[serde(default)]
    release: Option<Release>,
}

// 详情页「客户端下载」：后端识别的最新 Release 及其安装包资产
#[derive(Clone, Serialize, Deserialize)]
struct Release {
    #[serde(default)]
    tag: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Clone, Serialize, Deserialize)]
struct ReleaseAsset {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    url: String,
    #[serde(default)]
    platform: String, // android/ios/windows/macos/linux/other
    #[serde(default)]
    arch: String, // arm64/x64/arm/universal/""
}

async fn get<T: DeserializeOwned>(url: String) -> Result<T, String> {
    let res = gloo_net::http::Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.ok() {
        return Err(format!("服务器返回 {}", res.status()));
    }
    res.json::<T>().await.map_err(|e| e.to_string())
}

// ---------- 数据缓存（stale-while-revalidate） ----------
// 先显示缓存（内存优先，其次 LocalStorage），后台照常请求刷新；
// 过期缓存也先显示兜底（feed 24h / detail 7d 仅作新鲜度参考，不拦截显示），
// 刷新失败时有缓存就静默保留旧内容，无缓存才报错。
#[derive(Clone, Serialize, Deserialize)]
struct FeedCache {
    ts: f64,
    items: Vec<Repo>,
}

#[derive(Clone, Serialize, Deserialize)]
struct DetailCache {
    ts: f64,
    detail: Detail,
}

thread_local! {
    static FEED_MEM: std::cell::RefCell<std::collections::HashMap<String, FeedCache>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static DETAIL_MEM: std::cell::RefCell<std::collections::HashMap<String, DetailCache>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn feed_cache_get(url: &str) -> Option<FeedCache> {
    if let Some(c) = FEED_MEM.with(|m| m.borrow().get(url).cloned()) {
        return Some(c);
    }
    let c = LocalStorage::get::<FeedCache>(&format!("feed_cache:{url}")).ok()?;
    FEED_MEM.with(|m| m.borrow_mut().insert(url.to_string(), c.clone()));
    Some(c)
}

fn feed_cache_put(url: &str, items: &[Repo]) {
    let c = FeedCache { ts: now_ms(), items: items.to_vec() };
    FEED_MEM.with(|m| m.borrow_mut().insert(url.to_string(), c.clone()));
    let _ = LocalStorage::set(&format!("feed_cache:{url}"), &c);
}

fn detail_cache_get(name: &str) -> Option<DetailCache> {
    if let Some(c) = DETAIL_MEM.with(|m| m.borrow().get(name).cloned()) {
        return Some(c);
    }
    let c = LocalStorage::get::<DetailCache>(&format!("detail_cache:{name}")).ok()?;
    DETAIL_MEM.with(|m| m.borrow_mut().insert(name.to_string(), c.clone()));
    Some(c)
}

fn detail_cache_put(name: &str, detail: &Detail) {
    let c = DetailCache { ts: now_ms(), detail: detail.clone() };
    DETAIL_MEM.with(|m| m.borrow_mut().insert(name.to_string(), c.clone()));
    let _ = LocalStorage::set(&format!("detail_cache:{name}"), &c);
}

// ---------- 账号 ----------
#[derive(Clone, Copy)]
struct Auth {
    token: RwSignal<Option<String>>,
    email: RwSignal<Option<String>>,
}

#[derive(Deserialize)]
struct AuthResp {
    token: String,
    email: String,
}

#[derive(Deserialize)]
struct ApiError {
    error: String,
}

#[derive(Serialize)]
struct EmailPassword {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct EmailOnly {
    email: String,
}

#[derive(Serialize)]
struct EmailCode {
    email: String,
    code: String,
}

#[derive(Serialize)]
struct Purpose {
    purpose: &'static str,
}

#[derive(Serialize)]
struct ChangePassword {
    next: String,
    code: String,
}

#[derive(Serialize)]
struct FavItems {
    items: Vec<Repo>,
}

// 错误带状态码：启动同步时要区分 401（登录失效）和普通网络失败
type ApiResult<T> = Result<T, (u16, String)>;

async fn parse<T: DeserializeOwned>(res: gloo_net::http::Response) -> ApiResult<T> {
    if res.ok() {
        res.json::<T>().await.map_err(|e| (0, e.to_string()))
    } else {
        let status = res.status();
        match res.json::<ApiError>().await {
            Ok(e) => Err((status, e.error)),
            Err(_) => Err((status, format!("服务器返回 {status}"))),
        }
    }
}

async fn post<T: DeserializeOwned, B: Serialize>(path: &str, token: Option<&str>, body: &B) -> ApiResult<T> {
    let mut req = gloo_net::http::Request::post(&format!("{API}{path}"));
    if let Some(t) = token {
        req = req.header("authorization", &format!("Bearer {t}"));
    }
    let res = req.json(body).map_err(|e| (0, e.to_string()))?
        .send().await.map_err(|e| (0, e.to_string()))?;
    parse(res).await
}

async fn post_empty<T: DeserializeOwned>(path: &str, token: &str) -> ApiResult<T> {
    let res = gloo_net::http::Request::post(&format!("{API}{path}"))
        .header("authorization", &format!("Bearer {token}"))
        .send().await.map_err(|e| (0, e.to_string()))?;
    parse(res).await
}

async fn delete_req(path: &str, token: &str) -> ApiResult<serde::de::IgnoredAny> {
    let res = gloo_net::http::Request::delete(&format!("{API}{path}"))
        .header("authorization", &format!("Bearer {token}"))
        .send().await.map_err(|e| (0, e.to_string()))?;
    parse(res).await
}

async fn get_auth<T: DeserializeOwned>(path: &str, token: &str) -> ApiResult<T> {
    let res = gloo_net::http::Request::get(&format!("{API}{path}"))
        .header("authorization", &format!("Bearer {token}"))
        .send().await.map_err(|e| (0, e.to_string()))?;
    parse(res).await
}

// 用户推荐到精选的记录（status: pending 待审核 / approved 已通过 / rejected 已拒绝）
#[derive(Clone, Deserialize)]
struct Recommendation {
    full_name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    stars: u32,
    #[serde(default)]
    zh: Option<String>,
    status: String,
    #[serde(default)]
    created: i64,
}

// 把本地收藏推上云端合并，返回的完整列表替换本地（登录后、启动时共用）
async fn sync_favorites(token: &str, favs: RwSignal<Vec<Repo>>) -> ApiResult<()> {
    let items = favs.get_untracked();
    let list = post::<Vec<Repo>, _>("/favorites", Some(token), &FavItems { items }).await?;
    let _ = LocalStorage::set("fav", &list);
    favs.set(list);
    Ok(())
}

fn clear_auth(auth: Auth) {
    auth.token.set(None);
    auth.email.set(None);
    LocalStorage::delete("auth_token");
    LocalStorage::delete("auth_email");
}

// 60 秒倒计时；用代次号作废旧定时器，避免重复点击叠加加速
fn start_countdown(countdown: RwSignal<u32>, generation: RwSignal<u32>) {
    let gen = generation.get_untracked() + 1;
    generation.set(gen);
    countdown.set(60);
    let handle = leptos::leptos_dom::helpers::set_interval_with_handle(
        move || {
            if generation.get_untracked() == gen && countdown.get_untracked() > 0 {
                countdown.update(|n| *n -= 1);
            }
        },
        std::time::Duration::from_secs(1),
    );
    std::mem::forget(handle);
}

fn valid_email(email: &str) -> bool {
    let mut parts = email.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(user), Some(domain), None) => {
            !user.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        }
        _ => false,
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

// 客户端分页：总页数与夹紧后的有效页码（列表变短时不越界）
fn total_pages(len: usize) -> u32 {
    ((len + LOCAL_PAGE_SIZE - 1) / LOCAL_PAGE_SIZE).max(1) as u32
}

fn page_slice(list: Vec<Repo>, page: u32) -> Vec<Repo> {
    let page = page.clamp(1, total_pages(list.len())) as usize;
    list.into_iter().skip((page - 1) * LOCAL_PAGE_SIZE).take(LOCAL_PAGE_SIZE).collect()
}

// 项目 logo：用 owner 的 GitHub 头像（组织/个人都有），无 logo 的项目也自然有图
fn avatar_url(full_name: &str, size: u32) -> String {
    let owner = full_name.split('/').next().unwrap_or(full_name);
    format!("https://github.com/{owner}.png?size={size}")
}

// GitHub 语言官方色（linguist），未知语言灰色
fn lang_color(lang: &str) -> &'static str {
    match lang {
        "Rust" => "#dea584", "TypeScript" => "#3178c6", "JavaScript" => "#f1e05a",
        "Python" => "#3572A5", "Go" => "#00ADD8", "Java" => "#b07219",
        "C++" => "#f34b7d", "C" => "#555555", "Swift" => "#F05138",
        "Kotlin" => "#A97BFF", "Vue" => "#41b883", "Shell" => "#89e051",
        "HTML" => "#e34c26", "CSS" => "#663399", "PHP" => "#4F5D95",
        "Ruby" => "#701516", "Dart" => "#00B4AB", "Zig" => "#ec915c",
        _ => "#8b949e",
    }
}

fn cards(list: Vec<Repo>, open: RwSignal<Option<Repo>>) -> impl IntoView {
    list.into_iter()
        .map(|r| {
            let picked = r.clone();
            let text = r.zh.clone().or_else(|| r.description.clone()).unwrap_or_else(|| "暂无介绍".into());
            let up = r.delta.map(|d| format!("  今日 +{d}")).unwrap_or_default();
            let stars = if r.stars > 0 { format!("★ {}{}", r.stars, up) } else { "官方精选".to_string() };
            let avatar = avatar_url(&r.full_name, 96);
            let lang = r.language.clone().filter(|l| !l.is_empty()).map(|l| {
                let dot = format!("background:{}", lang_color(&l));
                view! { <span class="lang"><i class="lang-dot" style=dot></i>{l}</span> }
            });
            view! {
                <div class="card" on:click=move |_| open.set(Some(picked.clone()))>
                    <div class="avatar"><img src={avatar} loading="lazy" alt=""/></div>
                    <div class="card-body">
                        <b>{r.full_name.clone()}</b>
                        <p>{text}</p>
                        <small>{lang}<span class="stars">{stars}</span></small>
                    </div>
                </div>
            }
        })
        .collect_view()
}


// 平台名 + 简笔 SVG 图标（stroke=currentColor，颜色由 CSS 按 data-platform 给）
fn platform_meta(platform: &str) -> (&'static str, &'static str) {
    match platform {
        "android" => ("Android", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">",
            "<path d=\"M8 3.5 9.6 6M16 3.5 14.4 6\"/><path d=\"M5.5 10.5a6.5 6.5 0 0 1 13 0Z\"/>",
            "<path d=\"M5.5 12.5v5a1.8 1.8 0 0 0 1.8 1.8h9.4a1.8 1.8 0 0 0 1.8-1.8v-5\"/>",
            "<circle cx=\"9.4\" cy=\"8.6\" r=\".4\" fill=\"currentColor\"/><circle cx=\"14.6\" cy=\"8.6\" r=\".4\" fill=\"currentColor\"/>",
            "<path d=\"M3 12.5v4M21 12.5v4M9.5 19.3V21M14.5 19.3V21\"/></svg>")),
        "windows" => ("Windows", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"currentColor\" aria-hidden=\"true\">",
            "<path d=\"M3.5 5.2 10.8 4.2v7H3.5Z\"/><path d=\"M12.3 4 20.5 2.9v8.3h-8.2Z\"/>",
            "<path d=\"M3.5 12.8h7.3v7l-7.3-1Z\"/><path d=\"M12.3 12.8h8.2v8.3l-8.2-1.1Z\"/></svg>")),
        "macos" => ("macOS", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">",
            "<path d=\"M12.2 7.2c.5-1.9 2-3.2 3.9-3.4.1 2-1 3.6-2.6 4.3-.6.3-1.1-.1-1.3-.9Z\"/>",
            "<path d=\"M12 9.4c-1-1-2.5-1.4-3.8-.9C5.4 9.6 4.3 12.9 5.5 16.1c.8 2.4 2.3 4.4 3.9 4.4 1 0 1.4-.6 2.6-.6s1.6.6 2.6.6c1.6 0 3-2 3.9-4.3.4-1 .6-2 .6-2.9-1.5-.7-2.6-2.1-2.6-3.8 0-.6.2-1.2.5-1.8-.9-.5-2-.6-3-.2-.8.3-1.5.9-2 1.9Z\"/></svg>")),
        "ios" => ("iOS", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">",
            "<rect x=\"7\" y=\"2.8\" width=\"10\" height=\"18.4\" rx=\"2.6\"/><path d=\"M10.8 5.4h2.4\"/>",
            "<circle cx=\"12\" cy=\"17.8\" r=\".5\" fill=\"currentColor\"/></svg>")),
        "linux" => ("Linux", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">",
            "<path d=\"M12 3.2c2.9 0 4.6 2.4 4.6 5.6 0 2 .7 3.6 1.7 5.2.7 1.2 1.2 2.4 1.2 3.6 0 2-2.2 3.2-4.2 3.4l.6 1.8H8.1l.6-1.8c-2-.2-4.2-1.4-4.2-3.4 0-1.2.5-2.4 1.2-3.6 1-1.6 1.7-3.2 1.7-5.2 0-3.2 1.7-5.6 4.6-5.6Z\"/>",
            "<circle cx=\"9.8\" cy=\"8\" r=\".4\" fill=\"currentColor\"/><circle cx=\"14.2\" cy=\"8\" r=\".4\" fill=\"currentColor\"/>",
            "<path d=\"m10.6 10.2 1.4 1 1.4-1\"/></svg>")),
        _ => ("其他", concat!(
            "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">",
            "<path d=\"M12 3.5v10M7.5 9.5 12 14l4.5-4.5\"/><path d=\"M4.5 16.5v2A2.5 2.5 0 0 0 7 21h10a2.5 2.5 0 0 0 2.5-2.5v-2\"/></svg>")),
    }
}

fn fmt_size(size: u64) -> String {
    if size == 0 { return String::new(); }
    if size >= 1024 * 1024 {
        format!("{:.1} MB", size as f64 / 1048576.0)
    } else if size >= 1024 {
        format!("{:.0} KB", size as f64 / 1024.0)
    } else {
        format!("{size} B")
    }
}

// 详情页「客户端下载」区：当前平台资产排第一并高亮
fn release_view(rel: Release) -> impl IntoView {
    let cur = current_platform();
    let mut assets = rel.assets;
    assets.sort_by_key(|a| if a.platform == cur && !cur.is_empty() { 0 } else { 1 });
    let date = rel.published_at.as_deref()
        .map(|d| d.chars().take(10).collect::<String>())
        .unwrap_or_default();
    let main = assets.first().cloned();
    let rest: Vec<_> = assets.into_iter().skip(1).collect();
    view! {
        <section class="dl-card">
            <div class="dl-head">
                <h3>{if rel.tag.is_empty() { "客户端下载".to_string() } else { format!("客户端下载 · {}", rel.tag) }}</h3>
                {rel.prerelease.then(|| view! { <span class="dl-pre">"预发行"</span> })}
                {(!date.is_empty()).then(|| view! { <span class="dl-date">{date}</span> })}
            </div>
            {main.map(|a| {
                let (label, icon) = platform_meta(&a.platform);
                let arch = if a.arch.is_empty() { String::new() } else { format!(" · {}", a.arch) };
                let size = fmt_size(a.size);
                view! {
                    <a class="dl-main-btn" data-platform={a.platform.clone()} href={a.url.clone()} target="_blank">
                        <span class="dl-icon" inner_html=icon></span>
                        <span class="dl-main-text">
                            <b>{format!("下载 {label}{arch} 版")}</b>
                            <small>{a.name.clone()}</small>
                        </span>
                        {(!size.is_empty()).then(|| view! { <span class="dl-size">{size}</span> })}
                        <span class="dl-go">"↓"</span>
                    </a>
                }
            })}
            {(!rest.is_empty()).then(|| view! {
                <div class="dl-others">
                    {rest.into_iter().map(|a| {
                        let (label, icon) = platform_meta(&a.platform);
                        let arch = if a.arch.is_empty() { String::new() } else { format!(" {}", a.arch) };
                        view! {
                            <a class="dl-chip" data-platform={a.platform.clone()} href={a.url.clone()} target="_blank"
                                title={a.name.clone()}>
                                <span class="dl-chip-icon" inner_html=icon></span>
                                {format!("{label}{arch}")}
                            </a>
                        }
                    }).collect_view()}
                </div>
            })}
        </section>
    }
}

#[component]
fn Page(repo: Repo, open: RwSignal<Option<Repo>>, favs: RwSignal<Vec<Repo>>, auth: Auth,
        tab: RwSignal<&'static str>, notice: Msg) -> impl IntoView {
    let rec_msg: Msg = RwSignal::new(None);
    let rec_busy = RwSignal::new(false);
    let rec_done = RwSignal::new(false);
    let url = format!("{API}/detail?repo={}", encode(&repo.full_name));
    // 先显示缓存详情，后台刷新；无缓存才显示加载中，刷新失败有缓存则静默
    let cached_detail = detail_cache_get(&repo.full_name).map(|c| c.detail);
    let detail = RwSignal::new(cached_detail.clone().map(Ok::<Detail, String>));
    {
        let name = repo.full_name.clone();
        leptos::task::spawn_local(async move {
            match get::<Detail>(url).await {
                Ok(d) => {
                    detail_cache_put(&name, &d);
                    detail.set(Some(Ok(d)));
                }
                Err(e) => {
                    if cached_detail.is_none() {
                        detail.set(Some(Err(e)));
                    }
                }
            }
        });
    }
    let name = repo.full_name.clone();
    let saved = move || favs.with(|f| f.iter().any(|x| x.full_name == name));
    let item = repo.clone();
    let toggle = move |_| {
        let adding = !favs.with_untracked(|f| f.iter().any(|x| x.full_name == item.full_name));
        favs.update(|f| {
            f.retain(|x| x.full_name != item.full_name);
            if adding {
                f.insert(0, item.clone());
            }
            let _ = LocalStorage::set("fav", &*f);
        });
        // 已登录则同步云端；失败不阻塞本地收藏，下次登录/启动合并时补上
        if let Some(token) = auth.token.get_untracked() {
            let item = item.clone();
            leptos::task::spawn_local(async move {
                if adding {
                    let _ = post::<Vec<Repo>, _>("/favorites", Some(&token), &item).await;
                } else {
                    let _ = delete_req(&format!("/favorites?name={}", encode(&item.full_name)), &token).await;
                }
            });
        }
    };
    let rec_item = repo.clone();
    let recommend = move |_| {
        if rec_busy.get_untracked() || rec_done.get_untracked() {
            return;
        }
        let Some(token) = auth.token.get_untracked() else {
            // 未登录：关详情、切到「我的」，提示带过去显示在账号页顶部
            notice.set(Some((true, "登录后可推荐项目到精选".into())));
            open.set(None);
            tab.set("me");
            return;
        };
        rec_busy.set(true);
        rec_msg.set(None);
        let item = rec_item.clone();
        leptos::task::spawn_local(async move {
            let result = post::<serde::de::IgnoredAny, _>("/recommendations", Some(&token), &item).await;
            rec_busy.set(false);
            match result {
                Ok(_) => {
                    rec_done.set(true);
                    rec_msg.set(Some((false, "已推荐，等待管理员审核".into())));
                }
                Err((_, e)) => rec_msg.set(Some((true, e))),
            }
        });
    };
    view! {
        <div id="detail">
            <button id="back" on:click=move |_| open.set(None)>"‹ 返回"</button>" "
            <button on:click=toggle>{move || if saved() { "取消收藏" } else { "收藏" }}</button>" "
            <button prop:disabled={move || rec_busy.get() || rec_done.get()} on:click=recommend>
                {move || if rec_done.get() { "已推荐" } else if rec_busy.get() { "推荐中…" } else { "推荐到精选" }}
            </button>
            {move || rec_msg.get().map(|(err, text)| view! {
                <p class="rec-msg" class:err=err class:ok=!err>{text}</p>
            })}
            <div class="detail-head">
                <div class="avatar"><img src={avatar_url(&repo.full_name, 160)} loading="lazy" alt=""/></div>
                <div>
                    <h2>{repo.full_name.clone()}</h2>
                    <p>{repo.description.clone()}</p>
                </div>
            </div>
            {move || match detail.get() {
                None => view! { <p>"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p>{format!("加载失败：{e}")}</p> }.into_any(),
                Some(Ok(d)) => view! {
                    {d.release.filter(|r| !r.assets.is_empty()).map(release_view)}
                    {d.zh.map(|t| view! { <h3>"中文简介"</h3> <p>{t}</p> })}
                    {d.readme.map(|t| view! { <h3>"中文说明（项目自带）"</h3> <p style="white-space:pre-wrap">{t}</p> })}
                    {d.readme_url.map(|u| view! { <p><a href=u target="_blank">"查看完整中文说明"</a></p> })}
                    {(!d.issues.is_empty()).then(|| view! { <h3>"热门 Issue"</h3> })}
                    {d.issues.into_iter().map(|i| view! { <p><a href=i.html_url target="_blank">{i.title}</a></p> }).collect_view()}
                }.into_any(),
            }}
            <p><a href=repo.html_url.clone() target="_blank">"打开项目主页"</a></p>
        </div>
    }
}

#[derive(Clone, Copy)]
struct Feed {
    tab: RwSignal<&'static str>,
    sort: RwSignal<&'static str>,
    cat: RwSignal<&'static str>,
    query: RwSignal<String>,
    items: RwSignal<Vec<Repo>>, // 当前页（发现）或全量列表（精选/搜索，客户端分页）
    page: RwSignal<u32>,        // 发现 tab 的当前页码（1 起）
    loading: RwSignal<bool>,
    has_next: RwSignal<bool>,   // 发现 tab 是否还有下一页（本页满 30 条）
    error: RwSignal<Option<String>>,
    round: RwSignal<u64>, // 当前界面对应的请求序号，旧结果靠它丢弃
    seq: RwSignal<u64>,   // 单调递增的请求序号分配器
    inflight: RwSignal<Option<(String, u64)>>, // 在途请求的 URL+序号，防重复且可接回
}

const HOME_PAGE_SIZE: usize = 30; // 后端 feed 每页条数
const LOCAL_PAGE_SIZE: usize = 10; // 精选/搜索/收藏客户端每页条数

impl Feed {
    // 切换栏目、排序、分类或刷新时从第一页开始；不先清空，靠缓存即时填充避免闪白
    fn reset(self) {
        self.page.set(1);
        self.error.set(None);
        self.load(1);
    }

    // SWR 加载指定页：有缓存立刻显示（不转圈），后台请求成功后替换并写缓存；
    // 无缓存才清空旧栏目列表并显示加载中。快速切 tab 靠 round 丢弃旧结果不串数据。
    fn load(self, target: u32) {
        let tab = self.tab.get_untracked();
        let query = self.query.get_untracked();
        let url = match tab {
            "home" => format!("{API}/feed?tab={}&cat={}&page={target}", self.sort.get_untracked(), self.cat.get_untracked()),
            "pick" => format!("{API}/feed?tab=pick"),
            "search" if !query.is_empty() => format!("{API}/search?q={}", encode(&query)),
            _ => {
                // 收藏/我的/空搜索不走 feed 请求：作废在途结果，清掉残留列表与加载态
                self.seq.update_untracked(|r| *r += 1);
                self.round.set(self.seq.get_untracked());
                self.items.set(Vec::new());
                self.loading.set(false);
                self.has_next.set(false);
                return;
            }
        };
        self.page.set(target);
        self.error.set(None);
        let cached = feed_cache_get(&url);
        let had_cache = cached.is_some();
        match cached {
            Some(c) => {
                self.has_next.set(tab == "home" && c.items.len() >= HOME_PAGE_SIZE);
                self.items.set(c.items);
                self.loading.set(false);
            }
            None => {
                self.items.set(Vec::new());
                self.has_next.set(false);
                self.loading.set(true);
            }
        }
        // 同一 URL 已在后台请求中：不重复发，把界面序号接回那次请求，
        // 它回来时照常刷当前界面（切走又切回也不会残留上一栏目）
        if let Some((u, seq)) = self.inflight.get_untracked() {
            if u == url {
                self.round.set(seq);
                return;
            }
        }
        self.seq.update_untracked(|r| *r += 1);
        let round = self.seq.get_untracked();
        self.round.set(round);
        self.inflight.set(Some((url.clone(), round)));
        leptos::task::spawn_local(async move {
            let result = get::<Vec<Repo>>(url.clone()).await;
            if matches!(self.inflight.get_untracked(), Some((u, seq)) if u == url && seq == round) {
                self.inflight.set(None);
            }
            // 期间切换过栏目/页码：结果仍写缓存（数据本身有效），但不刷当前界面
            let current = self.round.get_untracked() == round;
            match result {
                Ok(list) => {
                    feed_cache_put(&url, &list);
                    if current {
                        self.loading.set(false);
                        self.has_next.set(tab == "home" && list.len() >= HOME_PAGE_SIZE);
                        self.items.set(list);
                    }
                }
                Err(e) => {
                    if current {
                        self.loading.set(false);
                        // 有缓存内容在显示时静默保留，无缓存才报错
                        if !had_cache {
                            self.error.set(Some(e));
                        }
                    }
                }
            }
        });
    }
}

// ---------- 我的（账号页） ----------
type Msg = RwSignal<Option<(bool, String)>>; // (是否错误, 文案)

// ---------- 版本检测 ----------
#[derive(Deserialize)]
struct Downloads {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    files: Vec<DownloadFile>,
}

#[derive(Deserialize)]
struct DownloadFile {
    platform: String,
    url: String,
}

// 当前系统平台（与后端 release assets 的 platform 取值一致），识别不了返回 ""
fn current_platform() -> &'static str {
    let ua = leptos::web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .unwrap_or_default()
        .to_lowercase();
    if ua.contains("android") { "android" }
    else if ua.contains("iphone") || ua.contains("ipad") { "ios" }
    else if ua.contains("windows") { "windows" }
    else if ua.contains("mac") { "macos" }
    else if ua.contains("linux") { "linux" } else { "" }
}

// 按当前系统挑安装包直链（R2），识别不了就回落地页
fn platform_download(files: &[DownloadFile]) -> String {
    let want = current_platform();
    files.iter().find(|f| f.platform == want)
        .map(|f| format!("https://faxian.yunzhi.dev{}", f.url))
        .unwrap_or_else(|| "https://faxian.yunzhi.dev/#download".into())
}

#[derive(Clone, PartialEq)]
enum UpdateState {
    Checking,
    Latest,
    Available(String, String), // 新版本号（不带 v 前缀）+ 本平台安装包直链
    Failed,
}

// 按 . 分段数字比较，容忍 v 前缀和段尾的非数字后缀（如 0.3.2-beta）
fn version_newer(latest: &str, current: &str) -> bool {
    fn parse(s: &str) -> Vec<u32> {
        s.trim().trim_start_matches(['v', 'V']).split('.')
            .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
            .collect()
    }
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

// 查线上最新版本更新状态；notice 传 Some 时（启动检测）有新版提示一次，每版只提示一次
fn check_update(update: RwSignal<UpdateState>, notice: Option<Msg>) {
    update.set(UpdateState::Checking);
    leptos::task::spawn_local(async move {
        match get::<Downloads>(format!("{API}/downloads")).await {
            Ok(d) => match d.version {
                Some(raw) => {
                    let latest = raw.trim().trim_start_matches(['v', 'V']).to_string();
                    if version_newer(&latest, VERSION) {
                        if let Some(notice) = notice {
                            if LocalStorage::get::<String>("update_notified").ok().as_deref() != Some(latest.as_str()) {
                                let _ = LocalStorage::set("update_notified", &latest);
                                notice.set(Some((false,
                                    format!("发现新版本 v{latest}，可在「我的」下载更新"))));
                            }
                        }
                        let dl = platform_download(&d.files);
                        update.set(UpdateState::Available(latest, dl));
                    } else {
                        update.set(UpdateState::Latest);
                    }
                }
                None => update.set(UpdateState::Failed),
            },
            Err(_) => update.set(UpdateState::Failed),
        }
    });
}

fn apply_login(auth: Auth, favs: RwSignal<Vec<Repo>>, msg: Msg, resp: AuthResp) {
    let _ = LocalStorage::set("auth_token", &resp.token);
    let _ = LocalStorage::set("auth_email", &resp.email);
    auth.token.set(Some(resp.token.clone()));
    auth.email.set(Some(resp.email));
    msg.set(Some((false, "登录成功，正在同步收藏…".into())));
    leptos::task::spawn_local(async move {
        match sync_favorites(&resp.token, favs).await {
            Ok(()) => msg.set(Some((false, "收藏已同步".into()))),
            Err((_, e)) => msg.set(Some((true, format!("登录成功，但收藏同步失败：{e}")))),
        }
    });
}

fn submit_credentials(mode: &'static str, email: String, password: String, code: String,
                      auth: Auth, favs: RwSignal<Vec<Repo>>, msg: Msg, busy: RwSignal<bool>) {
    if busy.get_untracked() {
        return;
    }
    let email = email.trim().to_lowercase();
    if !valid_email(&email) {
        msg.set(Some((true, "请输入正确的邮箱地址".into())));
        return;
    }
    if mode == "register" && password.chars().count() < 8 {
        msg.set(Some((true, "密码至少 8 位".into())));
        return;
    }
    if mode == "login" && password.is_empty() {
        msg.set(Some((true, "请输入密码".into())));
        return;
    }
    if mode == "code" && code.trim().is_empty() {
        msg.set(Some((true, "请输入邮箱验证码".into())));
        return;
    }
    busy.set(true);
    msg.set(None);
    leptos::task::spawn_local(async move {
        let result = match mode {
            "register" => post::<AuthResp, _>("/auth/register", None, &EmailPassword { email, password }).await,
            "code" => post::<AuthResp, _>("/auth/login-code", None, &EmailCode { email, code: code.trim().to_string() }).await,
            _ => post::<AuthResp, _>("/auth/login", None, &EmailPassword { email, password }).await,
        };
        busy.set(false);
        match result {
            Ok(resp) => apply_login(auth, favs, msg, resp),
            Err((_, e)) => msg.set(Some((true, e))),
        }
    });
}

// change=false 发登录验证码；change=true 发改密码验证码（带会话，邮箱由后端取账号邮箱）
fn send_code(email: String, token: Option<String>, change: bool,
             msg: Msg, busy: RwSignal<bool>, countdown: RwSignal<u32>, generation: RwSignal<u32>) {
    if busy.get_untracked() || countdown.get_untracked() > 0 {
        return;
    }
    let email = email.trim().to_lowercase();
    if !change && !valid_email(&email) {
        msg.set(Some((true, "请先输入正确的邮箱地址".into())));
        return;
    }
    busy.set(true);
    leptos::task::spawn_local(async move {
        let result = if change {
            match token {
                Some(t) => post::<serde::de::IgnoredAny, _>("/auth/code", Some(&t), &Purpose { purpose: "change" }).await,
                None => Err((401, "请先登录".into())),
            }
        } else {
            post::<serde::de::IgnoredAny, _>("/auth/code", None, &EmailOnly { email }).await
        };
        busy.set(false);
        match result {
            Ok(_) => {
                start_countdown(countdown, generation);
                msg.set(Some((false, "验证码已发送，请查收邮箱（10 分钟内有效）".into())));
            }
            Err((_, e)) => msg.set(Some((true, e))),
        }
    });
}

fn submit_change_password(token: String, next: String, code: String, msg: Msg, busy: RwSignal<bool>,
                          new_password: RwSignal<String>, change_code: RwSignal<String>) {
    if busy.get_untracked() {
        return;
    }
    if next.chars().count() < 8 {
        msg.set(Some((true, "新密码至少 8 位".into())));
        return;
    }
    if code.trim().is_empty() {
        msg.set(Some((true, "请输入邮箱验证码".into())));
        return;
    }
    busy.set(true);
    leptos::task::spawn_local(async move {
        let result = post::<serde::de::IgnoredAny, _>(
            "/auth/password", Some(&token), &ChangePassword { next, code: code.trim().to_string() }).await;
        busy.set(false);
        match result {
            Ok(_) => {
                new_password.set(String::new());
                change_code.set(String::new());
                msg.set(Some((false, "密码已修改".into())));
            }
            Err((_, e)) => msg.set(Some((true, e))),
        }
    });
}

#[component]
fn Account(auth: Auth, favs: RwSignal<Vec<Repo>>, notice: Msg, update: RwSignal<UpdateState>) -> impl IntoView {
    let mode = RwSignal::new("login"); // login | register | code
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let change_code = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let msg: Msg = RwSignal::new(None);
    let countdown = RwSignal::new(0u32);
    let generation = RwSignal::new(0u32);
    let change_countdown = RwSignal::new(0u32);
    let change_generation = RwSignal::new(0u32);
    let recs = RwSignal::new(Vec::<Recommendation>::new());
    let recs_error = RwSignal::new(None::<String>);
    // 进入「我的」/登录后拉取我的推荐；退出登录清空
    Effect::new(move |_| {
        match auth.token.get() {
            Some(token) => {
                notice.set(None);
                leptos::task::spawn_local(async move {
                    match get_auth::<Vec<Recommendation>>("/recommendations/mine", &token).await {
                        Ok(list) => {
                            if auth.token.get_untracked().as_deref() == Some(token.as_str()) {
                                recs.set(list);
                                recs_error.set(None);
                            }
                        }
                        Err((_, e)) => recs_error.set(Some(e)),
                    }
                });
            }
            None => {
                recs.set(Vec::new());
                recs_error.set(None);
            }
        }
    });

    view! {
        <div class="account">
            {move || msg.get().map(|(err, text)| view! {
                <p class="msg" class:err=err class:ok=!err>{text}</p>
            })}
            {move || if auth.token.get().is_some() {
                view! {
                    <div class="profile">
                        <div class="avatar">{move || auth.email.get().unwrap_or_default().chars().next()
                            .map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "◉".into())}</div>
                        <div>
                            <b>{move || auth.email.get().unwrap_or_default()}</b>
                            <p>{move || format!("已收藏 {} 个项目 · 收藏已开启云同步", favs.with(|f| f.len()))}</p>
                        </div>
                    </div>
                    <div class="auth-card">
                        <h3>"我的推荐"</h3>
                        <p class="hint">"推荐到精选的项目，管理员审核通过后会出现在精选里。"</p>
                        {move || match recs_error.get() {
                            Some(e) => view! { <p class="rec-empty">{format!("推荐列表加载失败：{e}")}</p> }.into_any(),
                            None if recs.with(|l| l.is_empty()) => view! {
                                <p class="rec-empty">"还没有推荐过项目，在项目详情页可推荐到精选"</p>
                            }.into_any(),
                            None => view! {
                                <div class="rec-list">
                                    {move || recs.get().into_iter().map(|r| {
                                        let (label, cls) = match r.status.as_str() {
                                            "approved" => ("已通过", "badge approved"),
                                            "rejected" => ("已拒绝", "badge rejected"),
                                            _ => ("待审核", "badge pending"),
                                        };
                                        view! {
                                            <div class="rec-row">
                                                <div class="avatar"><img src={avatar_url(&r.full_name, 64)} loading="lazy" alt=""/></div>
                                                <span class="rec-name">{r.full_name}</span>
                                                <span class=cls>{label}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any(),
                        }}
                    </div>
                    <form class="auth-card" on:submit=move |e| {
                        e.prevent_default();
                        if let Some(token) = auth.token.get_untracked() {
                            submit_change_password(token, new_password.get_untracked(), change_code.get_untracked(),
                                msg, busy, new_password, change_code);
                        }
                    }>
                        <h3>"修改密码"</h3>
                        <p class="hint">"验证码会发送到你的账号邮箱。"</p>
                        <label>"邮箱验证码"</label>
                        <div class="code-row">
                            <input type="text" inputmode="numeric" autocomplete="one-time-code" placeholder="6 位验证码"
                                prop:value=move || change_code.get()
                                on:input=move |e| change_code.set(event_target_value(&e)) />
                            <button type="button" class="code-btn"
                                prop:disabled={move || busy.get() || (change_countdown.get() > 0)}
                                on:click=move |_| send_code(String::new(), auth.token.get_untracked(), true,
                                    msg, busy, change_countdown, change_generation)>
                                {move || if change_countdown.get() > 0 {
                                    format!("{} 秒后重发", change_countdown.get())
                                } else { "获取验证码".into() }}
                            </button>
                        </div>
                        <label>"新密码"</label>
                        <input type="password" autocomplete="new-password" placeholder="至少 8 位"
                            prop:value=move || new_password.get()
                            on:input=move |e| new_password.set(event_target_value(&e)) />
                        <button type="submit" class="primary" prop:disabled={move || busy.get()}>"确认修改"</button>
                    </form>
                    <button class="logout" on:click=move |_| {
                        if let Some(token) = auth.token.get_untracked() {
                            leptos::task::spawn_local(async move {
                                let _ = post_empty::<serde::de::IgnoredAny>("/auth/logout", &token).await;
                            });
                        }
                        clear_auth(auth);
                        msg.set(Some((false, "已退出登录，本地收藏保留在本机".into())));
                    }>"退出登录"</button>
                }.into_any()
            } else {
                view! {
                    <div class="auth-card">
                        <div class="seg auth-seg">
                            <button type="button" class:on=move || mode.get() != "register"
                                on:click=move |_| mode.set("login")>"登录"</button>
                            <button type="button" class:on=move || mode.get() == "register"
                                on:click=move |_| mode.set("register")>"注册"</button>
                        </div>
                        <p class="hint">{move || match mode.get() {
                            "register" => "邮箱加密码即可注册，收藏会同步到云端，换设备不丢失。",
                            "code" => "验证码会发送到你的邮箱，忘记密码时也可以这样登录。",
                            _ => "登录后收藏自动云同步，换设备不丢失。",
                        }}</p>
                        <form on:submit=move |e| {
                            e.prevent_default();
                            submit_credentials(mode.get_untracked(), email.get_untracked(),
                                password.get_untracked(), code.get_untracked(), auth, favs, msg, busy);
                        }>
                            <label>"邮箱"</label>
                            <input type="email" autocomplete="email" placeholder="you@example.com"
                                prop:value=move || email.get()
                                on:input=move |e| email.set(event_target_value(&e)) />
                            {move || (mode.get() != "code").then(|| view! {
                                <label>"密码"</label>
                                <input type="password"
                                    autocomplete=move || if mode.get() == "register" { "new-password" } else { "current-password" }
                                    placeholder=move || if mode.get() == "register" { "至少 8 位" } else { "请输入密码" }
                                    prop:value=move || password.get()
                                    on:input=move |e| password.set(event_target_value(&e)) />
                            })}
                            {move || (mode.get() == "code").then(|| view! {
                                <label>"邮箱验证码"</label>
                                <div class="code-row">
                                    <input type="text" inputmode="numeric" autocomplete="one-time-code" placeholder="6 位验证码"
                                        prop:value=move || code.get()
                                        on:input=move |e| code.set(event_target_value(&e)) />
                                    <button type="button" class="code-btn"
                                        prop:disabled={move || busy.get() || (countdown.get() > 0)}
                                        on:click=move |_| send_code(email.get_untracked(), None, false,
                                            msg, busy, countdown, generation)>
                                        {move || if countdown.get() > 0 {
                                            format!("{} 秒后重发", countdown.get())
                                        } else { "获取验证码".into() }}
                                    </button>
                                </div>
                            })}
                            <button type="submit" class="primary" prop:disabled={move || busy.get()}>
                                {move || if busy.get() { "请稍候…" } else {
                                    match mode.get() { "register" => "注册并登录", "code" => "验证码登录", _ => "登录" }
                                }}
                            </button>
                        </form>
                        {move || (mode.get() != "register").then(|| view! {
                            <button type="button" class="link-btn" on:click=move |_| {
                                mode.set(if mode.get_untracked() == "code" { "login" } else { "code" });
                            }>{move || if mode.get() == "code" { "改用密码登录" } else { "忘记密码？用验证码登录" }}</button>
                        })}
                    </div>
                }.into_any()
            }}
            <div class="auth-card">
                <h3>"版本"</h3>
                <p class="hint">{format!("当前版本 v{VERSION}")}</p>
                <div class="code-row">
                    <p class="hint" style="flex:1;margin:0;align-self:center">
                        {move || match update.get() {
                            UpdateState::Checking => "检测中…".to_string(),
                            UpdateState::Latest => "已是最新版本".to_string(),
                            UpdateState::Available(v, _) => format!("发现新版本 v{v}"),
                            UpdateState::Failed => "检测失败".to_string(),
                        }}
                    </p>
                    <button type="button" class="code-btn" style="padding:9px 16px"
                        prop:disabled={move || update.get() == UpdateState::Checking}
                        on:click=move |_| check_update(update, None)>"检查更新"</button>
                </div>
                {move || match update.get() {
                    UpdateState::Available(_, dl) => view! {
                        <a class="primary" href={dl} target="_blank"
                            style="display:block;text-align:center;text-decoration:none;box-sizing:border-box">"下载新版本"</a>
                    }.into_any(),
                    _ => view! { <span></span> }.into_any(),
                }}
            </div>
        </div>
    }
}

#[component]
fn App() -> impl IntoView {
    let f = Feed {
        tab: RwSignal::new("home"),
        sort: RwSignal::new("up"),
        cat: RwSignal::new(""),
        query: RwSignal::new(String::new()),
        items: RwSignal::new(Vec::new()),
        page: RwSignal::new(1),
        loading: RwSignal::new(false),
        has_next: RwSignal::new(false),
        error: RwSignal::new(None),
        round: RwSignal::new(0),
        seq: RwSignal::new(0),
        inflight: RwSignal::new(None),
    };
    let local_page = RwSignal::new(1u32); // 精选/搜索/收藏的客户端页码
    let notice: Msg = RwSignal::new(None); // 详情页带到账号页的提示（如未登录推荐）
    let input = RwSignal::new(String::new());
    let favs = RwSignal::new(LocalStorage::get::<Vec<Repo>>("fav").unwrap_or_default());
    let open = RwSignal::new(None::<Repo>);
    let auth = Auth {
        token: RwSignal::new(LocalStorage::get::<String>("auth_token").ok()),
        email: RwSignal::new(LocalStorage::get::<String>("auth_email").ok()),
    };
    // 启动时已登录：本地收藏推上云端合并并拉回完整列表；401 说明登录失效，清掉状态
    if let Some(token) = auth.token.get_untracked() {
        leptos::task::spawn_local(async move {
            if let Err((401, _)) = sync_favorites(&token, favs).await {
                clear_auth(auth);
            }
        });
    }
    f.reset();
    // 启动时检测一次新版本（不阻塞界面），有新版经 notice 提示一次
    let update = RwSignal::new(UpdateState::Checking);
    check_update(update, Some(notice));
    view! {
        <header>
            <span>"发现"</span>
            <button on:click=move |_| f.reset()>"刷新"</button>
        </header>
        {move || notice.get().map(|(err, text)| view! {
            <div class="account">
                <p class="msg" class:err=err class:ok=!err>{text}</p>
            </div>
        })}
        {move || (f.tab.get() == "home").then(|| view! {
            <div class="row seg">
                {SORTS.into_iter().map(|(key, label)| view! {
                    <button class:on=move || f.sort.get() == key on:click=move |_| { f.sort.set(key); f.reset(); }>{label}</button>
                }).collect_view()}
            </div>
            <div class="row">
                {CATS.into_iter().map(|(key, label)| view! {
                    <button class:on=move || f.cat.get() == key on:click=move |_| { f.cat.set(key); f.reset(); }>{label}</button>
                }).collect_view()}
            </div>
        })}
        {move || (f.tab.get() == "search").then(|| view! {
            <form on:submit=move |e| {
                e.prevent_default();
                f.query.set(input.get().trim().to_string());
                local_page.set(1);
                f.reset();
            }>
                <input type="search" placeholder="搜索开源项目" prop:value=move || input.get()
                    on:input=move |e| input.set(event_target_value(&e)) />
                <button type="submit">"搜索"</button>
            </form>
        })}
        <main>
            {move || match f.tab.get() {
                "me" => view! { <Account auth favs notice update /> }.into_any(),
                "fav" => cards(page_slice(favs.get(), local_page.get()), open).into_any(),
                "home" => cards(f.items.get(), open).into_any(),
                _ => cards(page_slice(f.items.get(), local_page.get()), open).into_any(),
            }}
        </main>
        {move || {
            let tab = f.tab.get();
            if tab == "me" {
                return view! { <span></span> }.into_any();
            }
            if tab == "fav" {
                if favs.with(|l| l.is_empty()) {
                    return view! { <p class="tip">"还没有收藏"</p> }.into_any();
                }
                // 收藏：客户端分页
                return view! {
                    <div class="pager">
                        <button prop:disabled={move || local_page.get() <= 1}
                            on:click=move |_| {
                                let eff = local_page.get_untracked().clamp(1, total_pages(favs.with_untracked(|l| l.len())));
                                local_page.set(eff.saturating_sub(1).max(1));
                            }>"‹ 上一页"</button>
                        <span>{move || format!("第 {} 页", local_page.get().clamp(1, total_pages(favs.with(|l| l.len()))))}</span>
                        <button prop:disabled={move || local_page.get() >= total_pages(favs.with(|l| l.len()))}
                            on:click=move |_| local_page.update(|p| *p = (*p + 1).min(total_pages(favs.with_untracked(|l| l.len()))))>"下一页 ›"</button>
                    </div>
                }.into_any();
            }
            if f.loading.get() && f.items.with(|l| l.is_empty()) {
                return view! { <p class="tip">"加载中…"</p> }.into_any();
            }
            if tab == "search" && f.query.with(|q| q.is_empty()) {
                return view! { <p class="tip">"输入关键词搜索 GitHub 项目"</p> }.into_any();
            }
            if f.items.with(|l| l.is_empty()) {
                return match f.error.get() {
                    Some(e) => view! {
                        <p class="tip">{format!("加载失败：{e}")}</p>
                        <p class="tip"><button on:click=move |_| { f.round.update_untracked(|r| *r += 1); f.load(f.page.get_untracked()); }>"重试"</button></p>
                    }.into_any(),
                    None => view! { <p class="tip">"这里还没有内容"</p> }.into_any(),
                };
            }
            // 有内容：错误/加载提示在上，分页器在下
            let status = if f.loading.get() {
                view! { <p class="tip">"加载中…"</p> }.into_any()
            } else if let Some(e) = f.error.get() {
                view! {
                    <p class="tip">{format!("加载失败：{e}")} <button on:click=move |_| f.load(f.page.get_untracked())>"重试"</button></p>
                }.into_any()
            } else {
                view! { <span></span> }.into_any()
            };
            if tab == "home" {
                // 发现：后端真分页
                view! {
                    {status}
                    <div class="pager">
                        <button prop:disabled={move || f.loading.get() || f.page.get() <= 1}
                            on:click=move |_| f.load(f.page.get_untracked().saturating_sub(1).max(1))>"‹ 上一页"</button>
                        <span>{move || format!("第 {} 页", f.page.get())}</span>
                        <button prop:disabled={move || f.loading.get() || !f.has_next.get()}
                            on:click=move |_| f.load(f.page.get_untracked() + 1)>"下一页 ›"</button>
                    </div>
                }.into_any()
            } else {
                // 精选/搜索：客户端分页
                view! {
                    {status}
                    <div class="pager">
                        <button prop:disabled={move || local_page.get() <= 1}
                            on:click=move |_| {
                                let eff = local_page.get_untracked().clamp(1, total_pages(f.items.with_untracked(|l| l.len())));
                                local_page.set(eff.saturating_sub(1).max(1));
                            }>"‹ 上一页"</button>
                        <span>{move || format!("第 {} 页", local_page.get().clamp(1, total_pages(f.items.with(|l| l.len()))))}</span>
                        <button prop:disabled={move || local_page.get() >= total_pages(f.items.with(|l| l.len()))}
                            on:click=move |_| local_page.update(|p| *p = (*p + 1).min(total_pages(f.items.with_untracked(|l| l.len()))))>"下一页 ›"</button>
                    </div>
                }.into_any()
            }
        }}
        <footer>
            {TABS.into_iter().map(|(key, label, icon)| view! {
                <button data-tab=key class:on=move || f.tab.get() == key on:click=move |_| {
                    open.set(None);
                    if f.tab.get_untracked() != key {
                        f.tab.set(key);
                        local_page.set(1);
                        notice.set(None);
                        f.reset();
                    }
                }><i inner_html=icon></i>{label}</button>
            }).collect_view()}
        </footer>
        {move || open.get().map(|repo| view! { <Page repo open favs auth tab=f.tab notice /> })}
    }
}

fn main() {
    leptos::mount::mount_to_body(App)
}

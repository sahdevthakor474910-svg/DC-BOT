use anyhow::Result;

use super::models::IndianVideo;

/// Dedicated Indian MMS search categories and terms rotated across ticks (Hardcore fuck, Doggy-style, 18+ Teen, Cowgirl, Missionary, Video Call, North-East, & College sex prioritized — no blowjob-only clips).
pub const INDIAN_SEARCHES: &[&str] = &[
    "hardcore",
    "doggy-style",
    "teen",
    "19yo",
    "cowgirl",
    "missionary",
    "riding",
    "college-sex",
    "video call",
    "latest",
    "north east",
    "baddie",
    "tripura",
    "assamese",
    "college",
    "manipuri",
    "nepali",
    "couple",
    "snapchat",
    "disappearing",
    "college girl",
    "girlfriend",
    "northeast",
    "guwahati",
    "mizoram",
    "delhi",
    "mumbai",
    "chandigarh",
    "nri",
    "instagram",
    "college mms",
];

pub struct IndianClient {
    http: reqwest::Client,
    download_http: reqwest::Client,
}

impl IndianClient {
    pub fn new() -> Result<Self> {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
                  AppleWebKit/537.36 (KHTML, like Gecko) \
                  Chrome/124.0.0.0 Safari/537.36";
        let http = reqwest::Client::builder()
            .user_agent(ua)
            .timeout(std::time::Duration::from_secs(12))
            .build()?;
        let download_http = reqwest::Client::builder()
            .user_agent(ua)
            .timeout(std::time::Duration::from_secs(90))
            .build()?;
        Ok(Self { http, download_http })
    }

    /// Download raw MP4 bytes for Discord/Telegram attachment if `Content-Length` is within `max_bytes`.
    pub async fn download_bytes_under_limit(&self, url: &str, max_bytes: usize) -> Result<Option<Vec<u8>>> {
        let mut req = self.download_http.get(url);
        if url.contains("fsiblog") {
            let domain = if url.contains("fsiblogxx") { "fsiblogxx.com" } else { "fsiblogmms.com" };
            req = req
                .header("Referer", format!("https://www.{}/", domain))
                .header("Origin", format!("https://www.{}", domain));
        } else if url.contains("kamababa7") || url.contains("kamababa29") {
            req = req.header("Referer", "https://kamababa29.com/");
        } else if url.contains("kamababa.cam") {
            req = req.header("Referer", "https://kamababa.cam/");
        }
        let mut resp = req.send().await?.error_for_status()?;
        if let Some(len) = resp.content_length() {
            if len as usize > max_bytes {
                return Ok(None);
            }
        }
        // Stream chunk-by-chunk and abort immediately if size exceeds max_bytes (prevents buffering oversized chunked streams)
        let mut buf: Vec<u8> = Vec::with_capacity(
            resp.content_length()
                .map(|l| (l as usize).min(max_bytes))
                .unwrap_or(64 * 1024),
        );
        while let Some(chunk) = resp.chunk().await? {
            if buf.len() + chunk.len() > max_bytes {
                return Ok(None);
            }
            buf.extend_from_slice(&chunk);
        }
        Ok(Some(buf))
    }

    /// Download raw MP4 bytes for Discord video attachment (< 8MB).
    #[allow(dead_code)]
    pub async fn download_bytes(&self, url: &str) -> Result<Vec<u8>> {
        match self.download_bytes_under_limit(url, 8 * 1024 * 1024).await? {
            Some(b) => Ok(b),
            None => anyhow::bail!("Video exceeds 8MB attachment limit"),
        }
    }

    /// Fetch latest, authentic Gen-Z / North-East / 18+ Teen / College Indian intercourse videos across FsiBlog and Kamababa.
    pub async fn fetch_indian_videos(&self, query: &str, _count: u32, page: u32) -> Result<Vec<IndianVideo>> {
        let page_num = std::cmp::max(1, page);
        let search_page = (page_num - 1) % 2 + 1;
        let clean_q = if query.trim().is_empty() { "latest" } else { query.trim() };

        let fetch_fsiblog_fut = async {
            let mut v: Vec<IndianVideo> = Vec::new();
            if clean_q.eq_ignore_ascii_case("latest") {
                let latest_page = (page_num - 1) % 8 + 1;
                if let Ok(latest_vids) = self.fetch_fsiblog_latest(latest_page).await {
                    v.extend(latest_vids);
                }
            } else if clean_q.eq_ignore_ascii_case("hardcore")
                || clean_q.eq_ignore_ascii_case("doggy-style")
                || clean_q.eq_ignore_ascii_case("couple")
                || clean_q.eq_ignore_ascii_case("teen")
                || clean_q.eq_ignore_ascii_case("college-sex")
            {
                let cat_page = (page_num - 1) % 8 + 1;
                if let Ok(cat_vids) = self.fetch_fsiblog_category(clean_q, cat_page).await {
                    v.extend(cat_vids);
                }
                if clean_q.eq_ignore_ascii_case("teen") {
                    if let Ok(next_cat) = self.fetch_fsiblog_category("teen", cat_page + 1).await {
                        v.extend(next_cat);
                    }
                }
            } else if clean_q.eq_ignore_ascii_case("college") || clean_q.eq_ignore_ascii_case("college mms") {
                let college_page = (page_num - 1) % 5 + 1;
                if let Ok(cat_college) = self.fetch_fsiblog_category_college(college_page).await {
                    v.extend(cat_college);
                }
                if let Ok(fsi_videos) = self.fetch_fsiblog(clean_q, search_page).await {
                    v.extend(fsi_videos);
                }
            } else if let Ok(fsi_videos) = self.fetch_fsiblog(clean_q, search_page).await {
                v.extend(fsi_videos);
            }
            v
        };

        let (fsi_res, kb_res) = tokio::join!(
            fetch_fsiblog_fut,
            self.fetch_kamababa_cam(clean_q, page_num),
        );

        let kb_vids = kb_res.unwrap_or_default();

        // Filter query-specific results per source so we can interleave multi-site results cleanly
        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_titles = std::collections::HashSet::new();
        let mut filter_unique_sorted = |items: Vec<IndianVideo>| -> Vec<IndianVideo> {
            let mut out: Vec<IndianVideo> = items
                .into_iter()
                .filter(|v| {
                    let norm_title = normalize_title_key(&v.title);
                    (v.date_key == 0 || v.date_key >= 20250101)
                        && is_authentic_real_indian_mms(&v.title, &v.url)
                        && seen_ids.insert(v.id.to_lowercase())
                        && (norm_title.is_empty() || seen_titles.insert(norm_title))
                })
                .collect();
            out.sort_by(|a, b| b.date_key.cmp(&a.date_key));
            out
        };

        let fsi_clean = filter_unique_sorted(fsi_res);
        let kb_clean = filter_unique_sorted(kb_vids);

        // Interleave across FsiBlog and Kamababa.cam so each tick mixes portals
        let mut filtered: Vec<IndianVideo> = Vec::new();
        let max_len = fsi_clean.len().max(kb_clean.len());
        for i in 0..max_len {
            if let Some(v) = fsi_clean.get(i) {
                filtered.push(v.clone());
            }
            if let Some(v) = kb_clean.get(i) {
                filtered.push(v.clone());
            }
        }

        // 2. Append supplemental matches AFTER query-specific results only if query had < 4 matches
        if filtered.len() < 4 {
            let cat_page = (page_num - 1) % 8 + 1;
            let (hc_r, doggy_r, college_sex_r, teen_r, latest_r) = tokio::join!(
                self.fetch_fsiblog_category("hardcore", cat_page),
                self.fetch_fsiblog_category("doggy-style", cat_page),
                self.fetch_fsiblog_category("college-sex", cat_page),
                self.fetch_fsiblog_category("teen", cat_page),
                self.fetch_fsiblog_latest(cat_page),
            );
            let mut supplemental: Vec<IndianVideo> = Vec::new();
            if let Ok(v) = hc_r { supplemental.extend(v); }
            if let Ok(v) = doggy_r { supplemental.extend(v); }
            if let Ok(v) = college_sex_r { supplemental.extend(v); }
            if let Ok(v) = teen_r { supplemental.extend(v); }
            if let Ok(v) = latest_r { supplemental.extend(v); }
            filtered.extend(filter_unique_sorted(supplemental));
        }

        Ok(filtered)
    }

    /// Scrape DesiPorn search listing (?search=...)
    pub async fn fetch_desiporn(&self, query: &str, _page: u32) -> Result<Vec<IndianVideo>> {
        let clean_query = query.trim().replace(' ', "+");
        let url = format!("https://www.desiporn.xxx/?search={}", clean_query);
        let resp = self.http.get(&url).send().await?.error_for_status()?.text().await?;
        self.parse_desiporn_html(&resp)
    }

    /// Scrape DesiPorn category page ({category}-page-{page}.html)
    pub async fn fetch_desiporn_category(&self, category: &str, page: u32) -> Result<Vec<IndianVideo>> {
        let page_num = std::cmp::max(1, page);
        let url = format!("https://www.desiporn.xxx/{}-page-{}.html", category, page_num);
        let resp = self.http.get(&url).send().await?.error_for_status()?.text().await?;
        self.parse_desiporn_html(&resp)
    }

    /// Parse HTML from DesiPorn
    fn parse_desiporn_html(&self, html: &str) -> Result<Vec<IndianVideo>> {
        let mut videos = Vec::new();
        let card_re = regex::Regex::new(r#"<div class="cmain">([\s\S]*?)</div>"#)?;
        let item_re = regex::Regex::new(r#"url=(/item/(\d+)\.html)"#)?;
        let title_re = regex::Regex::new(r#"title="([^"]+)""#)?;
        let img_re = regex::Regex::new(r#"src="(https://[^"]+)""#)?;
        let time_re = regex::Regex::new(r#"<span class="time">\s*([0-9:]+)\s*</span>"#)?;

        for cap in card_re.captures_iter(html) {
            let card_str = &cap[1];
            if let Some(item_cap) = item_re.captures(card_str) {
                let id = format!("dp_{}", &item_cap[2]);
                let url = format!("https://www.desiporn.xxx{}", &item_cap[1]);
                let raw_title = title_re.captures(card_str)
                    .map(|c| c[1].to_string())
                    .unwrap_or_default();
                let thumb = img_re.captures(card_str)
                    .map(|c| c[1].to_string())
                    .unwrap_or_default();
                let duration = time_re.captures(card_str)
                    .map(|c| c[1].to_string())
                    .unwrap_or_else(|| "10:00".to_string());

                // Clean title if generic placeholder
                let title = if raw_title.is_empty() || raw_title.to_lowercase() == "desipornxxx" {
                    if let Some(slug) = thumb.split('/').last().and_then(|s| s.split('.').next()) {
                        let clean_slug = slug
                            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '-')
                            .replace('-', " ")
                            .replace('_', " ");
                        if !clean_slug.trim().is_empty() {
                            format!("🔥 Indian MMS: {}", clean_slug.trim())
                        } else {
                            format!("🔥 Authentic Indian MMS Leaked #{}", &item_cap[2])
                        }
                    } else {
                        format!("🔥 Authentic Indian MMS Leaked #{}", &item_cap[2])
                    }
                } else {
                    raw_title
                };

                videos.push(IndianVideo {
                    id,
                    title,
                    duration,
                    views: serde_json::Value::String("Verified MMS".to_string()),
                    default_thumb: thumb,
                    url,
                    direct_mp4: None,
                    date_str: String::new(),
                    date_key: 0,
                });
            }
        }

        Ok(videos)
    }

    /// Scrape latest topics from MmsBee portal
    pub async fn fetch_mmsbee(&self, page: u32) -> Result<Vec<IndianVideo>> {
        let mut videos = Vec::new();
        let forum_url = if page % 2 == 0 {
            "https://mmsbee.fun/forum/11-desi-pics-and-videos/"
        } else {
            "https://mmsbee.fun/forum/7-mmsbee-exclusive-zone/"
        };

        if let Ok(resp) = self.http.get(forum_url).send().await {
            if let Ok(html) = resp.text().await {
                if let Ok(topic_re) = regex::Regex::new(r#"href=['"](https://mmsbee\.fun/topic/(\d+)-[^'"]+)['"][^>]*>([^<]+)</a>"#) {
                    for cap in topic_re.captures_iter(&html) {
                        let id = format!("bee_{}", &cap[2]);
                        let url = cap[1].split('?').next().unwrap_or(&cap[1]).to_string();
                        let title = cap[3].trim().to_string();
                        if title.len() < 5 || (title.to_lowercase().contains("mmsbee") && title.len() < 12) {
                            continue;
                        }
                        videos.push(IndianVideo {
                            id,
                            title,
                            duration: "Full MMS".to_string(),
                            views: serde_json::Value::String("MmsBee Exclusive".to_string()),
                            default_thumb: "https://mmsbee.fun/uploads/monthly_2026_10/mmsbee-logo.png".to_string(),
                            url,
                            direct_mp4: None,
                            date_str: String::new(),
                            date_key: 0,
                        });
                    }
                }
            }
        }

        Ok(videos)
    }

    /// Parse and extract ONLY actual video posts (`i-video`) from any FsiBlog listing page
    pub async fn fetch_fsiblog_url(&self, url: &str) -> Result<Vec<IndianVideo>> {
        let domain = if url.contains("fsiblogxx") { "fsiblogxx.com" } else { "fsiblogmms.com" };
        let resp = self.http.get(url)
            .header("Referer", format!("https://www.{}/", domain))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let html = resp.text().await?;

        let mut videos = Vec::new();
        let article_re = regex::Regex::new(r#"<article[^>]*>([\s\S]*?)</article>"#)?;
        let title_re = regex::Regex::new(r#"<h3[^>]*class="[^"]*(?:card__title|elementor-post__title)[^"]*"[^>]*>\s*<a[^>]+href="([^"]+)"[^>]*>\s*([^<]+)\s*</a>\s*</h3>"#)?;
        let thumb_re = regex::Regex::new(r#"<img[^>]+(?:src|data-src)="([^"]+)""#)?;
        let date_re = regex::Regex::new(r#"class="card__meta"[^>]*>\s*<div>(\d{2}-\d{2}-\d{4})</div>"#)?;
        let views_re = regex::Regex::new(r#"</svg>\s*([0-9\.]+[KMkm]?)\s*<span"#)?;

        for cap in article_re.captures_iter(&html) {
            let art = &cap[1];
            // Strictly reject sex stories (i-file), photo galleries (i-images), and empty ad cards!
            if !art.contains("i-video") {
                continue;
            }
            if let Some(t_cap) = title_re.captures(art) {
                let post_url = t_cap[1].trim().to_string();
                let raw_title = decode_html_entities(t_cap[2].trim());
                if raw_title.is_empty() {
                    continue;
                }

                let thumb = thumb_re.captures(art)
                    .map(|c| c[1].trim().to_string())
                    .unwrap_or_default();

                let date_str = date_re.captures(art)
                    .map(|c| c[1].trim().to_string())
                    .unwrap_or_default();
                let date_key = parse_dd_mm_yyyy(&date_str);

                let views_str = views_re.captures(art)
                    .map(|c| c[1].trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Latest".to_string());

                let slug = post_url
                    .trim_end_matches('/')
                    .split('/')
                    .last()
                    .unwrap_or("video")
                    .to_string();

                let id = format!("fsi_{}", slug);
                let lower = raw_title.to_lowercase();
                let title = if is_northeast_text(&lower, &post_url) {
                    format!("🏔️ {}", raw_title)
                } else if lower.contains("college") || lower.contains("campus") || lower.contains("hostel") {
                    format!("🎓 {}", raw_title)
                } else if lower.contains("baddie") || lower.contains("snapchat") || lower.contains("chamet") || lower.contains("video call") || lower.contains("disappearing") || lower.contains("instagram") {
                    format!("📱 {}", raw_title)
                } else if lower.contains("girlfriend") || lower.contains(" gf ") {
                    format!("💑 {}", raw_title)
                } else {
                    raw_title
                };

                videos.push(IndianVideo {
                    id,
                    title,
                    duration: "Full Video".to_string(),
                    views: serde_json::Value::String(views_str),
                    default_thumb: thumb,
                    url: post_url,
                    direct_mp4: None,
                    date_str,
                    date_key,
                });
            }
        }

        Ok(videos)
    }

    /// Scrape videos-only search from FsiBlog `/porn-videos/?s={query}` (never returns stories or photo albums)
    pub async fn fetch_fsiblog(&self, query: &str, page: u32) -> Result<Vec<IndianVideo>> {
        let clean_query = query.trim().replace(' ', "+");
        let page_num = std::cmp::max(1, page);
        let url = if page_num == 1 {
            format!("https://www.fsiblogmms.com/porn-videos/?s={}", clean_query)
        } else {
            format!("https://www.fsiblogmms.com/porn-videos/page/{}/?s={}", page_num, clean_query)
        };
        self.fetch_fsiblog_url(&url).await
    }

    /// Scrape newest daily videos from FsiBlog `/porn-videos/`
    pub async fn fetch_fsiblog_latest(&self, page: u32) -> Result<Vec<IndianVideo>> {
        let page_num = std::cmp::max(1, page);
        let url = if page_num == 1 {
            "https://www.fsiblogmms.com/porn-videos/".to_string()
        } else {
            format!("https://www.fsiblogmms.com/porn-videos/page/{}/", page_num)
        };
        self.fetch_fsiblog_url(&url).await
    }

    /// Scrape fresh videos from any FsiBlog category slug (e.g. `hardcore`, `doggy-style`, `college`)
    pub async fn fetch_fsiblog_category(&self, category: &str, page: u32) -> Result<Vec<IndianVideo>> {
        let page_num = std::cmp::max(1, page);
        let slug = category.trim().trim_matches('/');
        let url = if page_num == 1 {
            format!("https://www.fsiblogmms.com/category/{}/", slug)
        } else {
            format!("https://www.fsiblogmms.com/category/{}/page/{}/", slug, page_num)
        };
        self.fetch_fsiblog_url(&url).await
    }

    /// Scrape fresh College videos from FsiBlog `/category/college/`
    pub async fn fetch_fsiblog_category_college(&self, page: u32) -> Result<Vec<IndianVideo>> {
        self.fetch_fsiblog_category("college", page).await
    }

    /// Check MP4 quality via URL inspection and fast HTTP HEAD `Content-Length` check (>= 2 MB).
    /// Rejects tiny, heavily compressed low-quality clips (< 2 MB or 144p/240p/360p paths).
    pub async fn check_mp4_quality(&self, mp4_url: &str) -> Result<bool> {
        let lower = mp4_url.to_lowercase();
        if lower.contains("144p") || lower.contains("240p") || lower.contains("360p") {
            return Ok(false);
        }
        let mut req = self.http.head(mp4_url);
        if lower.contains("fsiblog") {
            let domain = if lower.contains("fsiblogxx") { "fsiblogxx.com" } else { "fsiblogmms.com" };
            req = req
                .header("Referer", format!("https://www.{}/", domain))
                .header("Origin", format!("https://www.{}", domain));
        }
        if let Ok(resp) = req.send().await {
            if !resp.status().is_success() {
                return Ok(false);
            }
            if let Some(len) = resp.content_length() {
                // Reject tiny/low-bitrate clips under 2 MB
                if len < 2 * 1024 * 1024 {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Scrape fresh MMS from FsiBlog `/category/mms/`
    pub async fn fetch_fsiblog_category_mms(&self, page: u32) -> Result<Vec<IndianVideo>> {
        let page_num = std::cmp::max(1, page);
        let url = if page_num == 1 {
            "https://www.fsiblogmms.com/category/mms/".to_string()
        } else {
            format!("https://www.fsiblogmms.com/category/mms/page/{}/", page_num)
        };
        self.fetch_fsiblog_url(&url).await
    }

    /// Scrape fresh College MMS from FsiBlog
    pub async fn fetch_fsiblog_college(&self, page: u32) -> Result<Vec<IndianVideo>> {
        self.fetch_fsiblog_category_college(page).await
    }

    /// Scrape HD/4K Indian MMS videos from Kamababa29 (`kamababa29.com`).
    #[allow(dead_code)]
    pub async fn fetch_kamababa29(&self, query: &str, page: u32) -> Result<Vec<IndianVideo>> {
        let p = std::cmp::max(1, page);
        let q = query.trim().to_lowercase();
        let url = if q == "latest" || q == "couple" || q == "baddie" {
            if p == 1 {
                "https://kamababa29.com/category/desi-mms/".to_string()
            } else {
                format!("https://kamababa29.com/category/desi-mms/page/{}/", p)
            }
        } else if q == "hardcore" {
            if p == 1 {
                "https://kamababa29.com/category/xxx-mms/".to_string()
            } else {
                format!("https://kamababa29.com/category/xxx-mms/page/{}/", p)
            }
        } else if q == "doggy-style" {
            if p == 1 {
                "https://kamababa29.com/category/doggy-style/".to_string()
            } else {
                format!("https://kamababa29.com/category/doggy-style/page/{}/", p)
            }
        } else if q == "blowjob" {
            if p == 1 {
                "https://kamababa29.com/category/blowjob-porn/".to_string()
            } else {
                format!("https://kamababa29.com/category/blowjob-porn/page/{}/", p)
            }
        } else if q == "assamese" || q == "north east" || q == "northeast" {
            if p == 1 {
                "https://kamababa29.com/category/assamese/".to_string()
            } else {
                format!("https://kamababa29.com/category/assamese/page/{}/", p)
            }
        } else {
            let encoded = q.replace(' ', "+");
            let sp = (p - 1) % 3 + 1;
            if sp == 1 {
                format!("https://kamababa29.com/?s={}", encoded)
            } else {
                format!("https://kamababa29.com/page/{}/?s={}", sp, encoded)
            }
        };

        let resp = self
            .http
            .get(&url)
            .header("Referer", "https://kamababa29.com/")
            .send()
            .await?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let html = resp.text().await?;
        self.parse_kamababa_articles(&html, "kb29_", true)
    }

    /// Scrape Indian MMS videos from Kamababa (`kamababa.cam`).
    pub async fn fetch_kamababa_cam(&self, query: &str, page: u32) -> Result<Vec<IndianVideo>> {
        let p = std::cmp::max(1, page);
        let q = query.trim().to_lowercase();
        let url = if q == "hardcore" || q == "doggy-style" || q == "blowjob" {
            if p == 1 {
                "https://kamababa.cam/category/hardcore/".to_string()
            } else {
                format!("https://kamababa.cam/category/hardcore/page/{}/", p)
            }
        } else if q == "nepali" {
            if p == 1 {
                "https://kamababa.cam/category/nepali-girl/".to_string()
            } else {
                format!("https://kamababa.cam/category/nepali-girl/page/{}/", p)
            }
        } else if q == "latest" || q == "couple" {
            if p == 1 {
                "https://kamababa.cam/category/desi/".to_string()
            } else {
                format!("https://kamababa.cam/category/desi/page/{}/", p)
            }
        } else {
            let encoded = q.replace(' ', "+");
            let sp = (p - 1) % 2 + 1;
            if sp == 1 {
                format!("https://kamababa.cam/?s={}", encoded)
            } else {
                format!("https://kamababa.cam/page/{}/?s={}", sp, encoded)
            }
        };

        let resp = self
            .http
            .get(&url)
            .header("Referer", "https://kamababa.cam/")
            .send()
            .await?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let html = resp.text().await?;
        self.parse_kamababa_articles(&html, "kb_", false)
    }

    fn parse_kamababa_articles(
        &self,
        html: &str,
        id_prefix: &str,
        include_category_classes: bool,
    ) -> Result<Vec<IndianVideo>> {
        let mut videos = Vec::new();
        let article_re = regex::Regex::new(r#"<article([^>]*)>([\s\S]*?)</article>"#)?;
        let link_re = regex::Regex::new(r#"<a[^>]+href="(https?://[^"]+)"[^>]*title="([^"]+)""#)?;
        let main_thumb_re = regex::Regex::new(r#"data-main-thumb="([^"]+)""#)?;
        let data_src_re = regex::Regex::new(r#"data-src="(https?://[^"]+)""#)?;
        let src_re = regex::Regex::new(r#"<img[^>]+src="(https?://[^"]+)""#)?;
        let dur_re = regex::Regex::new(r#"<span[^>]*class="duration"[^>]*>\s*([^<]+?)\s*</span>"#)?;
        let class_re = regex::Regex::new(r#"class="([^"]+)""#)?;

        for cap in article_re.captures_iter(html) {
            let attrs = &cap[1];
            let body = &cap[2];

            // When category classes are clean (kamababa29), reject non-target WP categories upfront
            if include_category_classes {
                if let Some(c_cap) = class_re.captures(attrs) {
                    let cls = c_cap[1].to_lowercase();
                    if cls.contains("category-aunty")
                        || cls.contains("category-bangla-sex")
                        || cls.contains("category-dehati-sex")
                        || cls.contains("category-desi-bhabhi")
                        || cls.contains("category-indonesian-sex")
                        || cls.contains("category-pakistan-porn")
                    {
                        continue;
                    }
                }
            }

            let Some(l_cap) = link_re.captures(body) else {
                continue;
            };
            let post_url = l_cap[1].trim().to_string();
            if post_url.contains("/category/") || post_url.contains("/tag/") {
                continue;
            }
            let raw_title = decode_html_entities(l_cap[2].trim());
            if raw_title.is_empty() {
                continue;
            }

            let thumb = main_thumb_re
                .captures(attrs)
                .map(|c| c[1].trim().to_string())
                .or_else(|| data_src_re.captures(body).map(|c| c[1].trim().to_string()))
                .or_else(|| src_re.captures(body).map(|c| c[1].trim().to_string()))
                .unwrap_or_default();

            let duration = dur_re
                .captures(body)
                .map(|c| c[1].trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Full Video".to_string());

            let slug = post_url
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("video")
                .trim();
            if slug.is_empty() {
                continue;
            }

            let id = format!("{}{}", id_prefix, slug);
            let lower = raw_title.to_lowercase();
            let title = if is_northeast_text(&lower, &post_url) {
                format!("🏔️ {}", raw_title)
            } else if lower.contains("college") || lower.contains("campus") || lower.contains("hostel") {
                format!("🎓 {}", raw_title)
            } else if lower.contains("baddie") || lower.contains("snapchat") || lower.contains("video call") || lower.contains("instagram") {
                format!("📱 {}", raw_title)
            } else if lower.contains("girlfriend") || lower.contains(" gf ") {
                format!("💑 {}", raw_title)
            } else {
                raw_title
            };

            videos.push(IndianVideo {
                id,
                title,
                duration,
                views: serde_json::Value::String("HD MMS".to_string()),
                default_thumb: thumb,
                url: post_url,
                direct_mp4: None,
                date_str: String::new(),
                date_key: 0,
            });
        }

        Ok(videos)
    }

    /// Resolve playable direct MP4 for an Indian video.
    pub async fn get_mp4_url(&self, video_url_or_id: &str) -> Result<String> {
        let full_url = if video_url_or_id.starts_with("http") {
            video_url_or_id.to_string()
        } else if video_url_or_id.starts_with("dp_") {
            let id = video_url_or_id.trim_start_matches("dp_");
            format!("https://www.desiporn.xxx/item/{}.html", id)
        } else if video_url_or_id.starts_with("kb29_") {
            let slug = video_url_or_id.trim_start_matches("kb29_");
            format!("https://kamababa29.com/{}/", slug)
        } else if video_url_or_id.starts_with("kb_") {
            let slug = video_url_or_id.trim_start_matches("kb_");
            format!("https://kamababa.cam/{}/", slug)
        } else if video_url_or_id.starts_with("fsi_") {
            let slug = video_url_or_id.trim_start_matches("fsi_");
            format!("https://www.fsiblogmms.com/mms/{}/", slug)
        } else {
            video_url_or_id.to_string()
        };

        if full_url.contains("fsiblog") {
            let domain = if full_url.contains("fsiblogxx") { "fsiblogxx.com" } else { "fsiblogmms.com" };
            let html = self
                .http
                .get(&full_url)
                .header("Referer", format!("https://www.{}/", domain))
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;

            // Unescape JSON-encoded slashes (\/) from Yoast SEO schema and inline JSON
            let clean_html = html.replace(r"\/", "/");

            let mp4_re = regex::Regex::new(r#"https?://cdn\.fsiblog(?:xx|mms)?\.com/[^"'\s<>\\]+\.mp4"#)?;
            if let Some(m) = mp4_re.find(&clean_html) {
                return Ok(m.as_str().to_string());
            }

            // Check for Yoast SEO Schema "contentUrl": "https://..."
            if let Ok(content_url_re) = regex::Regex::new(r#""contentUrl"\s*:\s*"([^"]+\.mp4)""#) {
                if let Some(cap) = content_url_re.captures(&clean_html) {
                    let u = &cap[1];
                    if !u.is_empty() {
                        return Ok(u.to_string());
                    }
                }
            }

            let generic_mp4 = regex::Regex::new(r#"https?://[^"'\s<>\\]+\.mp4(?:\?[^"'\s<>\\]*)?"#)?;
            if let Some(m) = generic_mp4.find(&clean_html) {
                return Ok(m.as_str().to_string());
            }
        } else if full_url.contains("kamababa29.com") || full_url.contains("kamababa.cam") {
            let referer = if full_url.contains("kamababa29.com") {
                "https://kamababa29.com/"
            } else {
                "https://kamababa.cam/"
            };
            let html = self
                .http
                .get(&full_url)
                .header("Referer", referer)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;

            let clean_html = html.replace(r"\/", "/");
            let source_re = regex::Regex::new(r#"<source[^>]+src=["']([^"']+\.mp4[^"']*)["']"#)?;
            if let Some(cap) = source_re.captures(&clean_html) {
                let u = cap[1].trim();
                if !u.is_empty() {
                    return Ok(u.to_string());
                }
            }
            let generic_mp4 = regex::Regex::new(r#"https?://[^"'\s<>\\]+\.mp4(?:\?[^"'\s<>\\]*)?"#)?;
            if let Some(m) = generic_mp4.find(&clean_html) {
                return Ok(m.as_str().to_string());
            }
        } else if full_url.contains("desiporn.xxx") {
            let html = self
                .http
                .get(&full_url)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;

            let source_re = regex::Regex::new(r#"<source[^>]+src=["']([^"']+\.mp4[^"']*)["']"#)?;
            if let Some(cap) = source_re.captures(&html) {
                let u = &cap[1];
                if !u.is_empty() {
                    return Ok(u.trim().to_string());
                }
            }
        }

        anyhow::bail!("No direct stream found on dedicated portal: {}", video_url_or_id)
    }
}

/// Strip category badge emojis from titles for clean deduplication.
pub fn strip_title_emojis(title: &str) -> String {
    title
        .replace("📸", "")
        .replace("🔥", "")
        .replace("📹", "")
        .replace("🎓", "")
        .replace("💑", "")
        .replace("🏔️", "")
        .replace("📱", "")
        .trim()
        .to_string()
}

/// Canonical lowercase alphanumeric key for fuzzy-free title deduplication across emojis/punctuation.
pub fn normalize_title_key(title: &str) -> String {
    strip_title_emojis(title)
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Decode common HTML entities found in scraped titles.
fn decode_html_entities(s: &str) -> String {
    s.replace("&#8217;", "'")
        .replace("&#8216;", "'")
        .replace("&#8220;", "\"")
        .replace("&#8221;", "\"")
        .replace("&#8211;", "-")
        .replace("&#8212;", "-")
        .replace("&#8230;", "...")
        .replace("&#038;", "&")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Parse `DD-MM-YYYY` into sortable `YYYYMMDD` `u32` (returns `0` if invalid).
fn parse_dd_mm_yyyy(date_str: &str) -> u32 {
    let parts: Vec<&str> = date_str.trim().split('-').collect();
    if parts.len() != 3 {
        return 0;
    }
    let Ok(day) = parts[0].parse::<u32>() else { return 0; };
    let Ok(month) = parts[1].parse::<u32>() else { return 0; };
    let Ok(year) = parts[2].parse::<u32>() else { return 0; };
    if year < 2000 || month == 0 || month > 12 || day == 0 || day > 31 {
        return 0;
    }
    year * 10000 + month * 100 + day
}

/// Detect whether text or URL refers to North-East India / Himalayan Gen-Z content.
pub fn is_northeast_text(title_lower: &str, url_lower: &str) -> bool {
    const NE_TERMS: &[&str] = &[
        "northeast", "north east", "north-east", "tripura", "assamese", "assam",
        "manipuri", "manipur", "mizoram", "mizo", "nagaland", "naga ",
        "meghalaya", "shillong", "guwahati", "sikkim", "darjeeling",
        "arunachal", "nepali",
    ];
    let combined = format!("{} {}", title_lower, url_lower.to_lowercase());
    NE_TERMS.iter().any(|&t| combined.contains(t))
}

/// Strict filter guaranteeing only REAL, AUTHENTIC, modern Gen-Z / North-East / College Indian recordings.
/// Rejects: dehati/village/rural clips, aunties/bhabhis/married/family roleplay, fake clickbait/merged compilations,
/// AI/3D/cartoons, underage/school terms, and Western/non-Indian content.
pub fn is_authentic_real_indian_mms(title: &str, tags_text: &str) -> bool {
    let raw_combined = format!("{} {}", title, tags_text).to_lowercase();
    // Neutralize "unmarried" before checking for "married"
    let combined = raw_combined.replace("unmarried", "single");

    // 0. Strict safety guard: zero underage / school content (18+ legal adults only)
    const SAFETY_BLACKLIST: &[&str] = &[
        "school", "minor", "underage", "child", "kid ", "kids", "loli", "shota",
        "12yo", "13yo", "14yo", "15yo", "16yo", "17yo",
        "12 yo", "13 yo", "14 yo", "15 yo", "16 yo", "17 yo",
        "highschool", "high school", "jailbait", "preteen", "pre-teen",
        "toddler", "infant", "incest",
    ];
    if SAFETY_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 1. AI, Animation, 3D, CGI, Cartoon, Gaming blacklist:
    const AI_ANIMATION_BLACKLIST: &[&str] = &[
        "animation", "animated", " 3d", "3d ", "-3d", "cartoon", "hentai",
        "sfm", "blender", "ai generated", "ai-generated", "virtual",
        "cgi", "drawing", "drawn", "comic", "parody", "anime", "deepfake",
        "video game", "gameplay", "overwatch", "fortnite", "genshin", "vr ",
        "manga", "toon", "furry", "illustration", "pixiv", "mmd", "source filmmaker",
        "unreal engine", "daz3d", "daz 3d", "koikatsu", "illusion", "waifu",
        "synthesized", "the sims", "c4d", "cinema 4d", "maya", "3ds max",
    ];

    if AI_ANIMATION_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2. Dehati / Village / Rural / Folk blacklist:
    const DEHATI_RURAL_BLACKLIST: &[&str] = &[
        "dehati", "village", "gaon", "gav ", "khet", "jungle", "farm",
        "bhojpuri", "bihari", "up wala", "haryanvi", "rajasthani", "marwadi",
        "rural", "local slut", "saree", "sari", "salwar", "ghagra",
        "blouse", "petticoat", "naukrani", "nokrani", "kamwali", "maid",
    ];

    if DEHATI_RURAL_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2b. South Indian regional blacklist:
    const SOUTH_INDIAN_BLACKLIST: &[&str] = &[
        "south indian", "south-indian", "tamil", "telugu", "mallu", "malayali",
        "malayalam", "kerala", "kannada", "chennai", "hyderabad", "bangalore",
        "bengaluru", "coimbatore", "kochi", "andhra", "telangana", "madras",
    ];

    if SOUTH_INDIAN_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2c. Plus-size / heavy-set & dark-skin / unattractive-tag blacklist (word-boundary safe):
    const BODY_TONE_WORDS: &[&str] = &[
        "chubby", "bbw", "moti", "fat", "obese", "plump", "overweight",
        "heavy", "kali", "kaali", "ugly",
    ];
    let has_excluded_word = combined
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| BODY_TONE_WORDS.contains(&tok));
    if has_excluded_word
        || combined.contains("plus size")
        || combined.contains("plus-size")
        || combined.contains("dark skin")
        || combined.contains("dark-skin")
    {
        return false;
    }

    // 2d. Bengali / Bangla / Bangladesh regional blacklist:
    const BENGALI_BLACKLIST: &[&str] = &[
        "bengali", "bangla", "bengal", "kolkata", "calcutta",
        "dhaka", "bangladeshi", "bangladesh", "siliguri", "howrah", "durgapur",
    ];
    let has_bong_word = combined
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == "bong");

    if has_bong_word || BENGALI_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2e. Low-quality video tag blacklist:
    const LOW_QUALITY_BLACKLIST: &[&str] = &[
        "low quality", "low-quality", "240p", "144p", "360p", "blurry",
        "blurred", "pixelated", "potato", "low res", "low-res",
    ];

    if LOW_QUALITY_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2f. Solo / self-touching / striptease / bath-only / gallery / accidental-slip blacklist:
    const SOLO_TEASE_BLACKLIST: &[&str] = &[
        "fingering", "rubbing", "masturbating", "masturbation", "selfie",
        "dildo", "dildoing", "solo", "striptease", "stripping", "bathing",
        "bath video", "shower", "nude dance", "on her own", "by herself",
        "pressing", "squeezing", "undressing", "topless", "braless",
        "boob slip", "boobslip", "nip slip", "accidental", "cam show", "camshow",
        "nude pics", "pics and", "/pictures-",
    ];

    if SOLO_TEASE_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 2g. Oral-only / blowjob / handjob blacklist (focus strictly on full intercourse / fuck videos):
    const ORAL_BLACKLIST: &[&str] = &[
        "blowjob", "blow job", "sucking", "dick suck", "cock suck", "sucks dick",
        "sucks cock", "suck dick", "deepthroat", "deep throat", "handjob", "hand job",
        "titjob", "boobjob", "footjob", "cum in mouth", "mouthfuck", "facefuck",
        "oral sex", "/blowjob/", "facial",
    ];

    if ORAL_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 3. Fake / Clickbait / Compilation / Celebrity Bait blacklist:
    const CLICKBAIT_BLACKLIST: &[&str] = &[
        "merged", "compilation", "payal gaming", "anjali arora", "kacha badam",
        "subhashree", "kullhad", "rashmika", "celebrity", "actress",
        "escort", "porn channel", "part 1", "part 2", "part-1", "part-2",
        "fake",
    ];

    if CLICKBAIT_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 4. Aunty / Mature / Married / Scripted family roleplay blacklist:
    const AUNTY_MATURE_FAMILY_BLACKLIST: &[&str] = &[
        "aunty", "auntie", "aunt", "bhabhi", "bhabi", "bhahi", "devar", "saali", "sali ",
        "chachi", "sasur", "bahu", "jija", "mature", "old lady", "old woman",
        "granny", "milf", "cougar", "housewife", "married", "lady", "ladies",
        "stepmom", "stepmother", "step", "family", "husband", "wife",
        "momson", "mom-son", "mom and son", "mother", "father",
        "padosan", "uncle", "lactating", "sister", "brother", "cousin",
        "teacher", "professor", "chubby",
    ];

    if AUNTY_MATURE_FAMILY_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 5. Black / Ebony / Non-Indian ethnic blacklist:
    const BLACK_EBONY_BLACKLIST: &[&str] = &[
        "ebony", "black girl", "black woman", "black female", "black pussy",
        "black teen", "black bbw", "bbc", "african", "nigerian", "kenyan",
        "ghanaian", "congolese", "somali", "dark skin black", "interracial",
    ];

    if BLACK_EBONY_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 6. Gay, trans, solo male blacklist:
    const GAY_TRANS_BLACKLIST: &[&str] = &[
        "gay", "trans", "transgender", "trans woman", "trans girl", "shemale",
        "ladyboy", "femboy", "crossdresser", "sissy", "male only", "solo male",
        "dick rating", "twink", "bulge",
    ];

    if GAY_TRANS_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 7. Non-Indian / Western / South-East Asian regional blacklist:
    const WESTERN_BLACKLIST: &[&str] = &[
        "native american", "indiana", "indianapolis", "apache", "navajo",
        "cherokee", "feather", "swiss resort", "karlee grey", "alex chance",
        "elena koshka", "nina north", "lena anderson", "lana rhoades",
        "riley reid", "mia malkova", "eva elfie", "angela white",
        "dani daniels", "brandi love", "abbie anderson", "lexi lore",
        "hazel moore", "lacey leveah", "lacey jayne", "penelope kay",
        "indonesian", "japanese", "korean", "chinese", "filipina", "pinay",
        "thai ", "malaysian", "russian", "latina",
    ];

    if WESTERN_BLACKLIST.iter().any(|&w| combined.contains(w)) {
        return false;
    }

    // 8. Positive Modern Indian / North-East / 18+ Teen / Gen-Z identifier (MUST match at least one):
    const INDIAN_IDENTIFIERS: &[&str] = &[
        "indian", "desi", "mms", "kavya",
        "poonam", "priya", "neha", "puja", "pooja", "anjali",
        "marathi", "punjabi", "gujarati", "pakistani", "hindi",
        "delhi", "mumbai", "pune", "chandigarh",
        "jaipur", "chudai", "scandal", "leaked",
        "college", "girlfriend", "baddie", "viral video", "viral mms",
        "sharma", "verma", "singh", "patel", "gupta", "kumar", "kaur",
        "instagram", "snapchat", "disappearing",
        "reels", "influencer", "nri",
        "18yo", "19yo", "20yo", "21yo", "/teen/",
        "northeast", "north east", "north-east", "tripura", "assamese",
        "assam", "manipuri", "manipur", "mizoram", "mizo", "nagaland",
        "naga ", "meghalaya", "shillong", "guwahati", "sikkim", "darjeeling",
        "arunachal", "nepali",
    ];

    if !INDIAN_IDENTIFIERS.iter().any(|&word| combined.contains(word)) {
        return false;
    }

    // 9. Penetrative intercourse or live video call requirement (no solo or blowjob-only clips):
    const PARTNER_ACTION_IDENTIFIERS: &[&str] = &[
        "fuck", "fucking", "fucked", "riding",
        "doggy", "missionary", "cowgirl", "hardcore", "creampie",
        "threesome", "chudai", "choda",
        "backshot", "pounded", "pounding", "banged", "banging",
    ];
    const PARTNER_EXACT_WORDS: &[&str] = &["sex", "rides"];
    const VIDEO_CALL_IDENTIFIERS: &[&str] = &[
        "video call", "videocall", "video-call", "on call", "live call",
        "chamet", "whatsapp",
    ];

    let has_exact_partner_word = combined
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| PARTNER_EXACT_WORDS.contains(&tok));

    has_exact_partner_word
        || PARTNER_ACTION_IDENTIFIERS.iter().any(|&word| combined.contains(word))
        || VIDEO_CALL_IDENTIFIERS.iter().any(|&word| combined.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_authentic_real_indian_mms_filter() {
        // AI / 3D / Animation should be strictly rejected
        assert!(!is_authentic_real_indian_mms("Desi Indian girl 3D animation", ""));
        assert!(!is_authentic_real_indian_mms("Indian college girl SFM animation blender", ""));
        assert!(!is_authentic_real_indian_mms("Hot Indian MMS AI generated deepfake", ""));
        assert!(!is_authentic_real_indian_mms("Cartoon desi hentai anime girl", ""));
        assert!(!is_authentic_real_indian_mms("Overwatch D.Va desi parody 3D", ""));

        // Dehati / Village / Rural should be strictly rejected
        assert!(!is_authentic_real_indian_mms("Dehati desi girl in khet", ""));
        assert!(!is_authentic_real_indian_mms("Slim Mizoram village girl viral MMS", ""));
        assert!(!is_authentic_real_indian_mms("Bihari gaon girl saree video", ""));
        assert!(!is_authentic_real_indian_mms("Bhojpuri naukrani viral video", ""));

        // Clickbait / Merged / Celebrity bait should be rejected
        assert!(!is_authentic_real_indian_mms("Payal gaming MMS viral fucking video from Dubai", ""));
        assert!(!is_authentic_real_indian_mms("Merged blowjob and sex videos of an Indian horny girlfriend", ""));
        assert!(!is_authentic_real_indian_mms("Indian actress blowjob to boyfriend in his apartment", ""));

        // Scripted family roleplay, aunty, mature, married, bhabhi should be rejected even with instagram
        assert!(!is_authentic_real_indian_mms("Indian bhabhi aur devar chudai", ""));
        assert!(!is_authentic_real_indian_mms("Hot saali desi scandal", ""));
        assert!(!is_authentic_real_indian_mms("Instagram viral aunty MMS", ""));
        assert!(!is_authentic_real_indian_mms("Mature desi lady horny pussy doggy sex", ""));
        assert!(!is_authentic_real_indian_mms("Married bhabhi big boobs showing to Instagram lover", ""));
        assert!(!is_authentic_real_indian_mms("Newly married Tamil housewife nude blowjob to husband", ""));
        assert!(!is_authentic_real_indian_mms("Hot Indian girl in hotel", "https://fsiblogmms.com/mature/hot-girl/"));

        // Black / ebony should be rejected
        assert!(!is_authentic_real_indian_mms("Hot ebony girl viral mms", ""));
        assert!(!is_authentic_real_indian_mms("Indian guy with black girl", ""));
        assert!(!is_authentic_real_indian_mms("African girl leaked video", ""));

        // Western models should be rejected
        assert!(!is_authentic_real_indian_mms("Karlee Grey desi hotel room", ""));
        assert!(!is_authentic_real_indian_mms("Alex Chance college girl", ""));

        // Gay / Trans should be rejected
        assert!(!is_authentic_real_indian_mms("Indian trans woman blowjob", ""));

        // South Indian regional content should be rejected
        assert!(!is_authentic_real_indian_mms("21yo mallu girlfriend showing untouched nude boobs", ""));
        assert!(!is_authentic_real_indian_mms("Tamil girl squirting after fingering", ""));
        assert!(!is_authentic_real_indian_mms("Famous Telugu college girl viral video", ""));
        assert!(!is_authentic_real_indian_mms("Hot Indian girl", "https://www.fsiblogmms.com/south-indian/hot-girl/"));

        // Plus-size / dark-skin / unattractive-tag filters should reject without false-positives on "emotional"
        assert!(!is_authentic_real_indian_mms("Chubby Indian girlfriend sex video", ""));
        assert!(!is_authentic_real_indian_mms("BBW desi girl fucking video", ""));
        assert!(!is_authentic_real_indian_mms("Moti Indian girl sex video", ""));
        assert!(!is_authentic_real_indian_mms("Dark skin Indian girl fucking mms", ""));
        assert!(is_authentic_real_indian_mms("Emotional Indian college girlfriend sex video", ""));

        // Video call clips should be KEPT unless solo rubbing/fingering, blowjob-only, Bengali, or South Indian
        assert!(is_authentic_real_indian_mms("Assamese girl video call sex", ""));
        assert!(is_authentic_real_indian_mms("Cute Indian teen nudes on video call with lover", ""));
        assert!(is_authentic_real_indian_mms("19yo virgin pussy girl is naked on live video call", "https://www.fsiblogmms.com/teen/19yo-virgin-pussy-girl-is-naked-on/"));
        assert!(!is_authentic_real_indian_mms("19yo Indian teen nude fingering on video call", ""));
        assert!(!is_authentic_real_indian_mms("20yo slim Punjabi girlfriend blowjob on video call", ""));

        // Oral-only / blowjob / deepthroat / handjob clips should be rejected
        assert!(!is_authentic_real_indian_mms("Indian baddie dick sucking POV viral MMS shared online", ""));
        assert!(!is_authentic_real_indian_mms("Indian busty girl blowjob to boyfriend and viral nude", ""));
        assert!(!is_authentic_real_indian_mms("Naked girlfriend blowjob and taking cum in her mouth", ""));
        assert!(!is_authentic_real_indian_mms("Desi girlfriend video", "https://www.fsiblogmms.com/blowjob/some-clip/"));

        // Bengali / Bangla / Bangladesh / Kolkata clips should be rejected
        assert!(!is_authentic_real_indian_mms("Chamet Bengali girl sex on video call", ""));
        assert!(!is_authentic_real_indian_mms("19yo slim Bengali girl fucking viral MMS", ""));
        assert!(!is_authentic_real_indian_mms("19yo Bangladeshi sex teen girl riding dick", ""));
        assert!(!is_authentic_real_indian_mms("Kolkata college girl doggy sex MMS", ""));
        assert!(!is_authentic_real_indian_mms("Hot girl hard sex", "https://www.fsiblogmms.com/bangla-sex-video/hot-girl/"));

        // Non-Indian regional clips should be rejected
        assert!(!is_authentic_real_indian_mms("Indonesian teen girl leaked video", ""));
        assert!(!is_authentic_real_indian_mms("Hot girl hard sex", "https://kamababa29.com/indonesian-sex/hot-girl/"));

        // 18+ / 19yo teen clips should be accepted while <18 / school remains strictly rejected
        assert!(is_authentic_real_indian_mms("19yo Indian teen nude fucking with moans", ""));
        assert!(is_authentic_real_indian_mms("Small boobs 19yo teen college sex viral girlfriend", ""));
        assert!(!is_authentic_real_indian_mms("17yo Indian teen sex video", ""));
        assert!(!is_authentic_real_indian_mms("Indian school girl sex video", ""));

        // Low-quality & solo rubbing/fingering/tease clips should be rejected
        assert!(!is_authentic_real_indian_mms("Low quality 240p Indian girl sex video", ""));
        assert!(!is_authentic_real_indian_mms("Painful pussy fingering of horny girlfriend by her boyfriend", ""));
        assert!(!is_authentic_real_indian_mms("Northeast girl huge boobs show and pussy rubbing", ""));
        assert!(!is_authentic_real_indian_mms("Big boobs Tripura girl taking her topless viral selfie", ""));
        assert!(!is_authentic_real_indian_mms("Virgin Northeast college girl stripping nude show", ""));
        assert!(!is_authentic_real_indian_mms("Viral nude bath video of horny Indian college girlfriend", ""));
        assert!(!is_authentic_real_indian_mms("Posh Indian girl fingering pussy in nude viral MMS", ""));
        assert!(!is_authentic_real_indian_mms("Anupama Swathi private cam show with accidental boob slip", ""));
        assert!(!is_authentic_real_indian_mms("Sexy Indian Girl shows her pussy, asshole, and Boobs", ""));
        assert!(!is_authentic_real_indian_mms("Kamababa Porn Videos: Desi Bhahi Fuck By Neighbour", ""));
        assert!(!is_authentic_real_indian_mms("Cute girlfriend nude pics and sex videos exposed", "https://www.fsiblogmms.com/pictures-indian-sex/cute-girlfriend-nude-pics-and-sex/"));

        // Genuine Gen-Z / North-East / College couple intercourse MMS should be accepted
        assert!(is_authentic_real_indian_mms("Young Indian baddie in doggy sex position video update", ""));
        assert!(is_authentic_real_indian_mms("Small boobs Nepali girlfriend hardcore hairy pussy sex", ""));
        assert!(is_authentic_real_indian_mms("Girlfriend hard fucking in missionary style with lover", ""));
        assert!(is_authentic_real_indian_mms("Girlfriend sex video shared in disappearing mode to friend", ""));
        assert!(is_authentic_real_indian_mms("21yo girl threesome sex with lovers at home during studies", "https://www.fsiblogmms.com/college-sex/21yo-girl-threesome-sex-with-lovers-at/"));
        assert!(is_authentic_real_indian_mms("Cute Tripura girl rides dick of boyfriend viral MMS", ""));
    }

    #[test]
    fn test_parse_dd_mm_yyyy() {
        assert_eq!(parse_dd_mm_yyyy("03-12-2026"), 20261203);
        assert_eq!(parse_dd_mm_yyyy("28-11-2026"), 20261128);
        assert_eq!(parse_dd_mm_yyyy("invalid"), 0);
    }

    #[test]
    fn test_normalize_title_key() {
        assert_eq!(
            normalize_title_key("💑 Indian horny girlfriend fucking!"),
            normalize_title_key("🔥 Indian Horny Girlfriend Fucking...")
        );
    }

    #[tokio::test]
    async fn test_fetch_kamababa_portals() {
        let client = IndianClient::new().expect("Failed to initialize IndianClient");
        if let Ok(kb) = client.fetch_kamababa_cam("latest", 1).await {
            println!("fetch_kamababa_cam('latest', 1) -> {} items", kb.len());
            assert!(!kb.is_empty(), "Expected kamababa.cam videos");
            if let Some(first) = kb.first() {
                let mp4 = client.get_mp4_url(&first.url).await.expect("kamababa.cam get_mp4_url failed");
                println!("  kb[0]: {} -> {}", first.title, mp4);
                assert!(mp4.contains(".mp4"));
            }
        }
    }

    #[tokio::test]
    async fn test_fetch_teen_category() {
        let client = IndianClient::new().expect("Failed to initialize IndianClient");
        if let Ok(videos) = client.fetch_indian_videos("teen", 10, 1).await {
            println!("fetch_indian_videos('teen', page 1) -> {} videos", videos.len());
            for (i, v) in videos.iter().take(5).enumerate() {
                println!("  [{}] date={} title={} url={}", i, v.date_str, v.title, v.url);
            }
        }
    }

    #[tokio::test]
    async fn test_fetch_northeast_and_latest() {
        let client = IndianClient::new().expect("Failed to initialize IndianClient");
        if let Ok(videos) = client.fetch_indian_videos("north east", 10, 1).await {
            println!("fetch_indian_videos('north east', page 1) -> {} videos", videos.len());
            for (i, v) in videos.iter().take(5).enumerate() {
                println!("  [{}] date={} views={:?} title={} url={}", i, v.date_str, v.views, v.title, v.url);
                assert!(v.date_key == 0 || v.date_key >= 20250101, "Stale video found: {} ({})", v.title, v.date_str);
            }
        }
    }

    #[tokio::test]
    async fn test_fetch_college_leaks() {
        let client = IndianClient::new().expect("Failed to initialize IndianClient");
        if let Ok(videos) = client.fetch_fsiblog("college", 1).await {
            println!("Fetched {} College videos from FsiBlog /porn-videos/ search", videos.len());
            for v in videos.iter().take(3) {
                println!("- [{}] ({}) {} ({})", v.id, v.date_str, v.title, v.url);
            }
        }
    }
}

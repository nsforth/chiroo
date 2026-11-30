use anyhow::Result;
use clap::{Subcommand, ValueEnum};

use crate::api::Api;
use crate::models::{Banner, BannerRequest};
use crate::output::{print_json, print_kv, print_table};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum BannerKindValue {
    Toast,
    Modal,
}

impl BannerKindValue {
    fn as_str(self) -> &'static str {
        match self {
            Self::Toast => "toast",
            Self::Modal => "modal",
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum BannerIconValue {
    Info,
    Warning,
    Error,
}

impl BannerIconValue {
    fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum BannerCommand {
    /// List banners
    List {
        /// Print raw JSON instead of a table
        #[arg(long)]
        json: bool,
    },
    /// Show a banner by id
    Get {
        id: String,
        /// Print raw JSON instead of key/value lines
        #[arg(long)]
        json: bool,
    },
    /// Create a banner
    Create {
        #[arg(long, value_enum)]
        kind: BannerKindValue,
        #[arg(long)]
        title: String,
        #[arg(long)]
        body: String,
        #[arg(long, value_enum)]
        icon: Option<BannerIconValue>,
        /// Never auto-dismiss
        #[arg(long)]
        sticky: bool,
        /// Auto-dismiss duration in seconds
        #[arg(long)]
        duration: Option<i64>,
        /// Link URL (toast only)
        #[arg(long, value_name = "url")]
        link: Option<String>,
        /// Link label (toast only)
        #[arg(long, value_name = "label")]
        link_title: Option<String>,
        /// Start of the display window (RFC 3339)
        #[arg(long)]
        starts: Option<String>,
        /// End of the display window (RFC 3339)
        #[arg(long)]
        ends: Option<String>,
    },
    /// Update a banner; only given fields change
    Update {
        id: String,
        #[arg(long, value_enum)]
        kind: Option<BannerKindValue>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        body: Option<String>,
        #[arg(long, value_enum)]
        icon: Option<BannerIconValue>,
        /// Set the sticky flag
        #[arg(long, conflicts_with = "no_sticky")]
        sticky: bool,
        /// Unset the sticky flag
        #[arg(long)]
        no_sticky: bool,
        /// Set the auto-dismiss duration in seconds
        #[arg(long, conflicts_with = "clear_duration")]
        duration: Option<i64>,
        /// Remove the auto-dismiss duration
        #[arg(long)]
        clear_duration: bool,
        /// Set the link URL (toast only)
        #[arg(long, value_name = "url", conflicts_with = "clear_link")]
        link: Option<String>,
        /// Set the link label (toast only)
        #[arg(long, value_name = "label")]
        link_title: Option<String>,
        /// Remove the link and its label
        #[arg(long)]
        clear_link: bool,
        /// Set the window start (RFC 3339)
        #[arg(long, conflicts_with = "clear_starts")]
        starts: Option<String>,
        /// Remove the window start
        #[arg(long)]
        clear_starts: bool,
        /// Set the window end (RFC 3339)
        #[arg(long, conflicts_with = "clear_ends")]
        ends: Option<String>,
        /// Remove the window end
        #[arg(long)]
        clear_ends: bool,
    },
    /// Delete a banner
    Delete { id: String },
}

pub(crate) async fn run(api: &Api, command: BannerCommand) -> Result<()> {
    match command {
        BannerCommand::List { json } => cmd_banner_list(api, json).await,
        BannerCommand::Get { id, json } => cmd_banner_get(api, &id, json).await,
        BannerCommand::Create {
            kind,
            title,
            body,
            icon,
            sticky,
            duration,
            link,
            link_title,
            starts,
            ends,
        } => {
            cmd_banner_create(
                api,
                kind,
                &title,
                &body,
                icon,
                sticky,
                duration,
                &link,
                &link_title,
                &starts,
                &ends,
            )
            .await
        },
        BannerCommand::Update {
            id,
            kind,
            title,
            body,
            icon,
            sticky,
            no_sticky,
            duration,
            clear_duration,
            link,
            link_title,
            clear_link,
            starts,
            clear_starts,
            ends,
            clear_ends,
        } => {
            let sticky = if sticky {
                Some(true)
            } else if no_sticky {
                Some(false)
            } else {
                None
            };
            cmd_banner_update(
                api,
                &id,
                kind,
                &title,
                &body,
                icon,
                sticky,
                duration,
                clear_duration,
                link,
                link_title,
                clear_link,
                &starts,
                clear_starts,
                &ends,
                clear_ends,
            )
            .await
        },
        BannerCommand::Delete { id } => cmd_banner_delete(api, &id).await,
    }
}

async fn cmd_banner_list(api: &Api, json: bool) -> Result<()> {
    let banners: Vec<Banner> = api.get_json("/internal/api/banners", &[]).await?;
    if json {
        return print_json(&banners);
    }
    if banners.is_empty() {
        println!("No banners found");
        return Ok(());
    }
    let rows: Vec<Vec<String>> = banners
        .iter()
        .map(|banner| {
            let window = match (&banner.starts_at, &banner.ends_at) {
                (None, None) => "always".to_string(),
                _ => format!(
                    "{} -> {}",
                    banner.starts_at.as_deref().unwrap_or("always"),
                    banner.ends_at.as_deref().unwrap_or("always")
                ),
            };
            vec![
                banner.id.clone(),
                banner.kind.clone(),
                banner.title.clone(),
                if banner.active { "yes" } else { "no" }.to_string(),
                window,
                banner
                    .link_title
                    .as_deref()
                    .or(banner.link.as_deref())
                    .unwrap_or("-")
                    .to_string(),
            ]
        })
        .collect();
    print_table(&["ID", "KIND", "TITLE", "ACTIVE", "WINDOW", "LINK"], &rows);
    Ok(())
}

async fn cmd_banner_get(api: &Api, id: &str, json: bool) -> Result<()> {
    let banner: Banner = api
        .get_json(&format!("/internal/api/banners/{id}"), &[])
        .await?;
    if json {
        return print_json(&banner);
    }
    let mut fields: Vec<(&str, String)> = vec![
        ("id", banner.id.clone()),
        ("kind", banner.kind.clone()),
        ("title", banner.title.clone()),
        ("body", banner.body.clone()),
        ("icon", banner.icon.clone().unwrap_or_default()),
        ("sticky", banner.sticky.to_string()),
        (
            "duration",
            banner.duration.map(|d| d.to_string()).unwrap_or_default(),
        ),
        ("startsAt", banner.starts_at.clone().unwrap_or_default()),
        ("endsAt", banner.ends_at.clone().unwrap_or_default()),
        (
            "active",
            if banner.active { "yes" } else { "no" }.to_string(),
        ),
        ("createdAt", banner.created_at.clone()),
        ("updatedAt", banner.updated_at.clone()),
    ];
    if let Some(link) = banner.link.clone() {
        fields.push(("link", link));
    }
    if let Some(link_title) = banner.link_title.clone() {
        fields.push(("linkTitle", link_title));
    }
    print_kv(&fields);
    Ok(())
}

async fn cmd_banner_create(
    api: &Api,
    kind: BannerKindValue,
    title: &str,
    body: &str,
    icon: Option<BannerIconValue>,
    sticky: bool,
    duration: Option<i64>,
    link: &Option<String>,
    link_title: &Option<String>,
    starts: &Option<String>,
    ends: &Option<String>,
) -> Result<()> {
    let request = BannerRequest {
        kind: kind.as_str().to_string(),
        title: title.to_string(),
        body: body.to_string(),
        link: link.clone(),
        link_title: link_title.clone(),
        icon: icon.map(|i| i.as_str().to_string()),
        sticky,
        duration,
        starts_at: starts.clone(),
        ends_at: ends.clone(),
    };
    let banner: Banner = api
        .send_json(reqwest::Method::POST, "/internal/api/banners", &request)
        .await?;
    println!("Created banner {}", banner.id);
    Ok(())
}

async fn cmd_banner_update(
    api: &Api,
    id: &str,
    kind: Option<BannerKindValue>,
    title: &Option<String>,
    body: &Option<String>,
    icon: Option<BannerIconValue>,
    sticky: Option<bool>,
    duration: Option<i64>,
    clear_duration: bool,
    link: Option<String>,
    link_title: Option<String>,
    clear_link: bool,
    starts: &Option<String>,
    clear_starts: bool,
    ends: &Option<String>,
    clear_ends: bool,
) -> Result<()> {
    let existing: Banner = api
        .get_json(&format!("/internal/api/banners/{id}"), &[])
        .await?;

    let request = BannerRequest {
        kind: kind
            .map(|k| k.as_str().to_string())
            .unwrap_or(existing.kind),
        title: title.clone().unwrap_or(existing.title),
        body: body.clone().unwrap_or(existing.body),
        icon: icon
            .map(|i| Some(i.as_str().to_string()))
            .unwrap_or(existing.icon),
        sticky: sticky.unwrap_or(existing.sticky),
        duration: if clear_duration {
            None
        } else {
            duration.or(existing.duration)
        },
        link: if clear_link {
            None
        } else {
            link.or(existing.link)
        },
        link_title: if clear_link {
            None
        } else {
            link_title.or(existing.link_title)
        },
        starts_at: if clear_starts {
            None
        } else {
            starts.clone().or(existing.starts_at)
        },
        ends_at: if clear_ends {
            None
        } else {
            ends.clone().or(existing.ends_at)
        },
    };
    let banner: Banner = api
        .send_json(
            reqwest::Method::PUT,
            &format!("/internal/api/banners/{id}"),
            &request,
        )
        .await?;
    println!("Updated banner {}", banner.id);
    Ok(())
}

async fn cmd_banner_delete(api: &Api, id: &str) -> Result<()> {
    api.delete(&format!("/internal/api/banners/{id}")).await?;
    println!("Deleted banner {id}");
    Ok(())
}

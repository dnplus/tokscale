pub mod amp;
pub mod antigravity;
pub mod cursor;
mod paths;
mod process_liveness;
pub mod subprocess;
pub mod warp;

#[allow(dead_code)]
mod tui {
    pub mod glyph_probe;
    pub mod i18n;
    pub mod settings;
    pub mod themes;
}
#[allow(dead_code)]
mod ui_glyphs;

mod commands {
    pub mod usage;
}
pub use commands::usage;

pub use usage::{claude, codex, helpers};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageMetric {
    pub label: String,
    pub used_percent: f64,
    pub remaining_percent: f64,
    pub remaining_label: Option<String>,
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageResetCredits {
    pub available_count: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<UsageResetCredit>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageResetCredit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ComputeUnits {
    pub balance: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consumption_rate_hourly: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_runtimes: Option<u64>,
}

impl ComputeUnits {
    pub fn summary(&self) -> String {
        let mut text = format!("{:.2} CU", self.balance);
        if let Some(rate) = self.consumption_rate_hourly {
            text.push_str(&format!(" · {rate:.2} CU/hr"));
        }
        if let Some(count) = self.active_runtimes {
            text.push_str(&format!(" · {count} active"));
        }
        text
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct UsageCreditStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compute_units: Option<ComputeUnits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_credits: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlimited: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overage_limit_reached: Option<bool>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageSpendControl {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub individual_limit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UsageFreshness {
    pub fetched_at: u64,
    pub stale: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageOutput {
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<UsageAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_source: Option<String>,
    pub plan: Option<String>,
    pub email: Option<String>,
    pub metrics: Vec<UsageMetric>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_credits: Option<UsageResetCredits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_status: Option<UsageCreditStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend_control: Option<UsageSpendControl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freshness: Option<UsageFreshness>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageAccount {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub is_active: bool,
}

impl UsageAccount {
    pub fn label_name(&self) -> Option<&str> {
        self.label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
    }

    pub fn short_id(&self) -> String {
        let id = self.id.trim();
        if id.is_empty() {
            return "unknown".to_string();
        }

        let char_count = id.chars().count();
        if char_count <= 12 {
            return id.to_string();
        }

        let head: String = id.chars().take(6).collect();
        let tail: String = id
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("{head}...{tail}")
    }

    pub fn display_name(&self) -> String {
        self.label_name()
            .map(str::to_string)
            .unwrap_or_else(|| format!("Account {}", self.short_id()))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UsageFetchDiagnostic {
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<UsageAccount>,
    #[serde(default)]
    pub kind: UsageFetchDiagnosticKind,
    #[serde(default)]
    pub severity: UsageFetchDiagnosticSeverity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<helpers::UsageFailureReason>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageFetchDiagnosticKind {
    #[default]
    FetchFailed,
    ImportCurrentLoginFailed,
    ProviderPanicked,
    PartialUsage,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageFetchDiagnosticSeverity {
    Info,
    Warning,
    #[default]
    Error,
}

impl UsageFetchDiagnostic {
    pub fn is_issue(&self) -> bool {
        self.kind != UsageFetchDiagnosticKind::PartialUsage
    }

    pub fn new(
        provider: impl Into<String>,
        account: Option<UsageAccount>,
        message: impl Into<String>,
    ) -> Self {
        Self::with_kind(
            provider,
            account,
            UsageFetchDiagnosticKind::FetchFailed,
            UsageFetchDiagnosticSeverity::Error,
            message,
        )
    }

    pub fn with_kind(
        provider: impl Into<String>,
        account: Option<UsageAccount>,
        kind: UsageFetchDiagnosticKind,
        severity: UsageFetchDiagnosticSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            provider: provider.into(),
            account,
            kind,
            severity,
            reason: None,
            message: message.into(),
        }
    }

    pub fn from_error(
        provider: impl Into<String>,
        account: Option<UsageAccount>,
        error: &anyhow::Error,
    ) -> Self {
        let reason = helpers::failure_reason(error);
        let message = match reason {
            // reqwest's own text names the URL but not what happened.
            Some(helpers::UsageFailureReason::Timeout)
                if error.downcast_ref::<helpers::UsageFailure>().is_none() =>
            {
                format!("request timed out; check the network, then retry ({error})")
            }
            _ => error.to_string(),
        };
        Self {
            reason,
            ..Self::new(provider, account, message)
        }
    }

    pub fn display_name(&self) -> String {
        match &self.account {
            Some(account) => format!("{} ({})", self.provider, account.display_name()),
            None => self.provider.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct UsageFetchReport {
    pub outputs: Vec<UsageOutput>,
    pub diagnostics: Vec<UsageFetchDiagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageFetchIntent {
    CliReadOnly,
    TuiSurface,
}

impl UsageFetchReport {
    pub fn from_outputs(outputs: Vec<UsageOutput>) -> Self {
        Self {
            outputs,
            diagnostics: Vec::new(),
        }
    }

    pub fn from_error(
        provider: &'static str,
        account: Option<UsageAccount>,
        error: anyhow::Error,
    ) -> Self {
        Self {
            outputs: Vec::new(),
            diagnostics: vec![UsageFetchDiagnostic::from_error(provider, account, &error)],
        }
    }

    pub fn extend(&mut self, other: UsageFetchReport) {
        self.outputs.extend(other.outputs);
        self.diagnostics.extend(other.diagnostics);
    }
}

impl UsageOutput {
    pub fn compute_units(&self) -> Option<&ComputeUnits> {
        self.credit_status.as_ref()?.compute_units.as_ref()
    }

    pub fn freshness_label(&self) -> Option<String> {
        let freshness = self.freshness.as_ref()?;
        let updated = i64::try_from(freshness.fetched_at)
            .ok()
            .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
            .map(|time| time.format("%Y-%m-%d %H:%M UTC").to_string())
            .unwrap_or_else(|| "time unavailable".to_string());
        let state = if freshness.stale { "Cached" } else { "Updated" };
        Some(format!("{state} {updated}"))
    }

    pub fn account_display_name(&self) -> Option<String> {
        let account = self.account.as_ref()?;

        if let Some(label) = account.label_name() {
            return Some(label.to_string());
        }

        if let Some(email) = self
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(email.to_string());
        }

        Some(account.display_name())
    }

    pub fn display_name(&self) -> String {
        match &self.account {
            Some(_) => format!(
                "{} ({})",
                self.provider,
                self.account_display_name().unwrap_or_default()
            ),
            None => self.provider.clone(),
        }
    }
}

pub fn desktop_quota_report() -> UsageFetchReport {
    usage::fetch_all_report_with_intent(UsageFetchIntent::CliReadOnly)
}

pub fn desktop_quota() -> Vec<UsageOutput> {
    desktop_quota_report().outputs
}

/// A contended `LockFileEx` on Windows fails with `ERROR_LOCK_VIOLATION`,
/// which `std` leaves uncategorised instead of mapping to `WouldBlock`.
///
/// Deliberately not behind `cfg(windows)`: the bug this guards against only
/// reproduces on a platform CI does not run, so keeping the constant
/// unconditional is what lets the classification be unit-tested at all. No
/// Unix `flock` failure uses errno 33, so matching it everywhere cannot
/// disguise a genuine error as contention.
const WINDOWS_ERROR_LOCK_VIOLATION: i32 = 33;

/// Whether `err` means "another process already holds this lock" rather than a
/// real I/O failure.
///
/// Only `WouldBlock` used to count, so on Windows a second scheduled run hit
/// the error arm and the caller's `unwrap` panicked — a run that found another
/// already in progress failed instead of stepping aside.
pub fn is_lock_contention(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::WouldBlock
        || err.raw_os_error() == Some(WINDOWS_ERROR_LOCK_VIOLATION)
}

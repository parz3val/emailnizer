use crate::models::{EmailAnalysis, EmailCategory};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriageStrategy {
    SkipLlmNotImportant,
    RunLlm,
    RunLlmCautious,
}

pub fn triage_strategy(subject: &str, from: &str, snippet: &str, body: &str) -> TriageStrategy {
    let haystack = mail_haystack(subject, from, snippet, body);

    if is_likely_bulk_mail(subject, from, snippet, body) {
        if has_genuine_life_deadline(&haystack) && !has_fake_deadline_urgency(&haystack) {
            TriageStrategy::RunLlmCautious
        } else {
            TriageStrategy::SkipLlmNotImportant
        }
    } else if has_fake_deadline_urgency(&haystack) && !has_genuine_life_deadline(&haystack) {
        TriageStrategy::SkipLlmNotImportant
    } else {
        TriageStrategy::RunLlm
    }
}

pub fn heuristic_category(subject: &str, from: &str, snippet: &str, body: &str) -> EmailCategory {
    let haystack = mail_haystack(subject, from, snippet, body);

    if is_promotion(&haystack) {
        return EmailCategory::Promotion;
    }
    if is_marketing(&haystack) {
        return EmailCategory::Marketing;
    }
    if is_product_update(&haystack) {
        return EmailCategory::Updates;
    }
    if is_likely_bulk_mail(subject, from, snippet, body) {
        return EmailCategory::Useless;
    }

    EmailCategory::Useless
}

pub fn is_likely_bulk_mail(subject: &str, from: &str, snippet: &str, body: &str) -> bool {
    let haystack = mail_haystack(subject, from, snippet, body);

    const SENDER_MARKERS: &[&str] = &[
        "noreply@",
        "no-reply@",
        "donotreply@",
        "do-not-reply@",
        "notifications@",
        "notification@",
        "newsletter@",
        "news@",
        "updates@",
        "update@",
        "marketing@",
        "promo@",
        "mailer-daemon@",
        "bounce@",
    ];

    if SENDER_MARKERS.iter().any(|marker| haystack.contains(marker)) {
        return true;
    }

    const CONTENT_MARKERS: &[&str] = &[
        "unsubscribe",
        "newsletter",
        "mailing list",
        "view in browser",
        "manage your preferences",
        "email preferences",
        "you are receiving this email because",
        "marketing email",
        "we thought you'd like",
        "recommended for you",
    ];

    CONTENT_MARKERS.iter().any(|marker| haystack.contains(marker))
}

fn is_promotion(haystack: &str) -> bool {
    const MARKERS: &[&str] = &[
        "limited time offer",
        "special offer",
        "shop now",
        "flash sale",
        "exclusive deal",
        "promo code",
        "discount code",
        "percent off",
        "% off",
        "buy now",
        "claim your",
        "free shipping",
        "coupon",
        "clearance",
        "deal of the day",
    ];

    MARKERS.iter().any(|marker| haystack.contains(marker))
        || has_fake_deadline_urgency(haystack)
}

fn is_marketing(haystack: &str) -> bool {
    const MARKERS: &[&str] = &[
        "promotional",
        "learn more about",
        "discover our",
        "introducing our",
        "meet our",
        "marketing email",
        "brand story",
        "customer spotlight",
    ];

    MARKERS.iter().any(|marker| haystack.contains(marker))
}

fn is_product_update(haystack: &str) -> bool {
    const MARKERS: &[&str] = &[
        "product update",
        "new features",
        "what's new",
        "whats new",
        "release notes",
        "changelog",
        "weekly digest",
        "daily digest",
        "monthly digest",
        "version ",
        "software update",
        "app update",
        "maintenance window",
        "service update",
        "status update",
    ];

    MARKERS.iter().any(|marker| haystack.contains(marker))
}

pub fn has_fake_deadline_urgency(haystack: &str) -> bool {
    const MARKERS: &[&str] = &[
        "sale ends",
        "offer expires",
        "offer ends",
        "limited time",
        "act now",
        "don't miss",
        "dont miss",
        "last chance",
        "today only",
        "hours left",
        "flash sale",
        "ends tonight",
        "ends soon",
        "while supplies last",
        "exclusive deal",
        "final hours",
        "before it's gone",
        "before its gone",
        "claim now",
        "shop before",
        "price goes up",
        "countdown",
        "urgent offer",
        "limited stock",
        "one day only",
        "48 hours only",
        "72 hours only",
    ];

    MARKERS.iter().any(|marker| haystack.contains(marker))
}

pub fn has_genuine_life_deadline(haystack: &str) -> bool {
    const MARKERS: &[&str] = &[
        "payment due",
        "invoice due",
        "bill due",
        "rent due",
        "mortgage payment",
        "past due",
        "overdue balance",
        "account suspended",
        "account will be closed",
        "service will be terminated",
        "court date",
        "hearing scheduled",
        "jury duty",
        "visa expires",
        "passport expires",
        "license expires",
        "renew by",
        "expiration date",
        "tax return due",
        "tax deadline",
        "filing deadline",
        "appointment on",
        "appointment scheduled",
        "interview on",
        "interview scheduled",
        "flight departs",
        "check-in opens",
        "prescription refill",
        "medical appointment",
        "surgery scheduled",
        "lease expires",
        "insurance expires",
        "premium due",
        "tuition due",
        "registration closes",
        "application deadline",
        "submit by",
        "due by",
        "must respond by",
        "respond by",
        "pay by",
    ];

    MARKERS.iter().any(|marker| haystack.contains(marker))
}

pub fn refine_analysis(
    analysis: &mut EmailAnalysis,
    subject: &str,
    from: &str,
    snippet: &str,
    body: &str,
) {
    let haystack = mail_haystack(subject, from, snippet, body);
    let bulk = is_likely_bulk_mail(subject, from, snippet, body);
    let fake_urgency = has_fake_deadline_urgency(&haystack);
    let real_deadline = has_genuine_life_deadline(&haystack);

    if fake_urgency && !real_deadline {
        analysis.category = EmailCategory::Promotion;
        analysis.needs_reply = false;
        analysis.reminder = None;
        return;
    }

    if bulk && analysis.category == EmailCategory::Important && !real_deadline {
        analysis.category = heuristic_category(subject, from, snippet, body);
        analysis.needs_reply = false;
        if analysis
            .reminder
            .as_ref()
            .is_some_and(|text| text.to_ascii_lowercase().contains("reply"))
        {
            analysis.reminder = None;
        }
    }
}

fn mail_haystack(subject: &str, from: &str, snippet: &str, body: &str) -> String {
    format!("{subject}\n{from}\n{snippet}\n{}", truncate(body, 4000)).to_ascii_lowercase()
}

fn truncate(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        input.chars().take(max_chars).collect::<String>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_and_promo_detection() {
        assert!(is_likely_bulk_mail(
            "Weekly digest",
            "news@company.com",
            "unsubscribe",
            ""
        ));
        assert!(has_fake_deadline_urgency("sale ends tonight"));
        assert!(!has_genuine_life_deadline("sale ends tonight"));
        assert!(has_genuine_life_deadline("rent due by march 15"));
        assert_eq!(
            heuristic_category("Flash sale ends tonight", "promo@shop.com", "50% off", ""),
            EmailCategory::Promotion
        );
    }
}

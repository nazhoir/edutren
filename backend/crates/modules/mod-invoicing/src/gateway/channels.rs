//! The ways to pay online, by names of our own, and what every provider calls them.

use super::provider::Provider;

pub struct Method {
    pub code: &'static str,
    pub label: &'static str,
    /// The channel a payment is recorded under: `VA`, `QRIS`, `EWALLET`, `RETAIL`, or `CARD`.
    pub channel: &'static str,
    midtrans: Option<&'static str>,
    xendit: Option<&'static str>,
    doku: Option<&'static str>,
}

const fn method(
    code: &'static str,
    label: &'static str,
    channel: &'static str,
    midtrans: Option<&'static str>,
    xendit: Option<&'static str>,
    doku: Option<&'static str>,
) -> Method {
    Method {
        code,
        label,
        channel,
        midtrans,
        xendit,
        doku,
    }
}

#[rustfmt::skip]
pub const METHODS: &[Method] = &[
    method("QRIS", "QRIS", "QRIS", Some("other_qris"), Some("QRIS"), Some("QRIS")),
    method("VA_BCA", "BCA", "VA", Some("bca_va"), Some("BCA"), Some("VIRTUAL_ACCOUNT_BCA")),
    method("VA_BRI", "BRI", "VA", Some("bri_va"), Some("BRI"), Some("VIRTUAL_ACCOUNT_BRI")),
    method("VA_BNI", "BNI", "VA", Some("bni_va"), Some("BNI"), Some("VIRTUAL_ACCOUNT_BNI")),
    method("VA_MANDIRI", "Mandiri", "VA", Some("echannel"), Some("MANDIRI"), Some("VIRTUAL_ACCOUNT_BANK_MANDIRI")),
    method("VA_BSI", "BSI", "VA", Some("bsi_va"), Some("BSI"), Some("VIRTUAL_ACCOUNT_BANK_SYARIAH_MANDIRI")),
    method("VA_PERMATA", "Permata", "VA", Some("permata_va"), Some("PERMATA"), Some("VIRTUAL_ACCOUNT_BANK_PERMATA")),
    method("VA_CIMB", "CIMB Niaga", "VA", Some("cimb_va"), Some("CIMB"), Some("VIRTUAL_ACCOUNT_BANK_CIMB")),
    method("VA_DANAMON", "Danamon", "VA", Some("danamon_va"), None, Some("VIRTUAL_ACCOUNT_BANK_DANAMON")),
    method("VA_BTN", "BTN", "VA", None, None, Some("VIRTUAL_ACCOUNT_BTN")),
    method("VA_BJB", "BJB", "VA", None, Some("BJB"), None),
    method("VA_MUAMALAT", "Muamalat", "VA", None, Some("MUAMALAT"), None),
    method("GOPAY", "GoPay", "EWALLET", Some("gopay"), None, None),
    method("OVO", "OVO", "EWALLET", None, Some("OVO"), Some("EMONEY_OVO")),
    method("DANA", "DANA", "EWALLET", None, Some("DANA"), Some("EMONEY_DANA")),
    method("SHOPEEPAY", "ShopeePay", "EWALLET", Some("shopeepay"), Some("SHOPEEPAY"), Some("EMONEY_SHOPEE_PAY")),
    method("LINKAJA", "LinkAja", "EWALLET", None, Some("LINKAJA"), Some("EMONEY_LINKAJA")),
    method("ALFAMART", "Alfamart", "RETAIL", Some("alfamart"), Some("ALFAMART"), Some("ONLINE_TO_OFFLINE_ALFA")),
    method("INDOMARET", "Indomaret", "RETAIL", Some("indomaret"), Some("INDOMARET"), Some("ONLINE_TO_OFFLINE_INDOMARET")),
    method("CARD", "Kartu kredit atau debit", "CARD", Some("credit_card"), Some("CREDIT_CARD"), Some("CREDIT_CARD")),
];

impl Method {
    /// What the provider calls it; `None` when the provider does not offer it.
    pub fn at(&self, provider: Provider) -> Option<&'static str> {
        match provider {
            Provider::Midtrans => self.midtrans,
            Provider::Xendit => self.xendit,
            Provider::Doku => self.doku,
        }
    }

    /// How it reads in a sentence: "virtual account BCA", "QRIS", "GoPay".
    pub fn spoken(&self) -> String {
        if self.channel == "VA" {
            format!("virtual account {}", self.label)
        } else {
            self.label.to_string()
        }
    }
}

pub fn find(code: &str) -> Option<&'static Method> {
    METHODS.iter().find(|method| method.code == code)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_method_is_offered_by_someone_under_one_name() {
        let mut codes = HashSet::new();
        for method in METHODS {
            assert!(codes.insert(method.code), "ganda: {}", method.code);
            assert!(
                Provider::ALL
                    .iter()
                    .any(|provider| method.at(*provider).is_some()),
                "{} tanpa penyedia",
                method.code
            );
            assert!(method.code.len() <= 20);
        }
        for provider in Provider::ALL {
            let names: Vec<_> = METHODS.iter().filter_map(|m| m.at(provider)).collect();
            let once: HashSet<_> = names.iter().collect();
            assert_eq!(once.len(), names.len(), "{provider:?}");
        }
    }

    #[test]
    fn a_bank_reads_as_a_virtual_account() {
        assert_eq!(find("VA_BCA").unwrap().spoken(), "virtual account BCA");
        assert_eq!(find("GOPAY").unwrap().spoken(), "GoPay");
        assert!(find("PULSA").is_none());
    }
}

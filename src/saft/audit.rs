use crate::nomenclatures::Store;
use crate::saft::model::{AuditCheck, AuditReport, AuditStatus, Document};
use crate::saft::xmlnode::round2;
use std::collections::HashMap;

pub fn is_valid_account_id(doc: &Document, acc_id: &str) -> bool {
    !acc_id.is_empty()
        && acc_id.chars().all(|c| c.is_ascii_digit())
        && doc.master_files.account_map.contains_key(acc_id)
}

pub fn run_audit(doc: &Document, noms: &Store) -> AuditReport {
    let mut checks = Vec::new();
    let gl = &doc.general_ledger;
    let cur = if doc.header.currency.is_empty() {
        "RON"
    } else {
        &doc.header.currency
    };

    // 1. Invalid/missing AccountIDs in GL & Invoices
    let bad_gl: Vec<_> = gl
        .lines
        .iter()
        .filter(|l| !is_valid_account_id(doc, &l.account_id))
        .collect();
    if !bad_gl.is_empty() {
        let samples: Vec<String> = bad_gl
            .iter()
            .take(4)
            .map(|l| {
                let a = if l.account_id.is_empty() {
                    "LIPSĂ"
                } else {
                    &l.account_id
                };
                format!("{} (cont: \"{a}\")", l.transaction_id)
            })
            .collect();
        checks.push(AuditCheck {
            status: AuditStatus::Error,
            title: format!(
                "{} linii contabile au AccountID invalid sau lipsă",
                bad_gl.len()
            ),
            desc: format!("Exemple: {}", samples.join(", ")),
            action_text: Some("Deschide Linii Contabile".into()),
            action_view: Some("gl-lines".into()),
            filter_key: Some("account".into()),
            filter_val: Some(bad_gl[0].account_id.clone()),
        });
    }

    let mut bad_sales = 0usize;
    let mut bad_purch = 0usize;
    let mut bad_inv_samples = Vec::new();
    let mut first_bad_inv = String::new();
    for inv in &doc.source_documents.sales_invoices.invoices {
        for l in &inv.lines {
            if !is_valid_account_id(doc, &l.account_id) {
                bad_sales += 1;
                if first_bad_inv.is_empty() {
                    first_bad_inv = inv.invoice_no.clone();
                }
                if bad_inv_samples.len() < 4 {
                    bad_inv_samples.push(format!("{} (linia {})", inv.invoice_no, l.line_number));
                }
            }
        }
    }
    for inv in &doc.source_documents.purchase_invoices.invoices {
        for l in &inv.lines {
            if !is_valid_account_id(doc, &l.account_id) {
                bad_purch += 1;
                if first_bad_inv.is_empty() {
                    first_bad_inv = inv.invoice_no.clone();
                }
                if bad_inv_samples.len() < 4 {
                    bad_inv_samples.push(format!("{} (linia {})", inv.invoice_no, l.line_number));
                }
            }
        }
    }
    if bad_sales + bad_purch > 0 {
        checks.push(AuditCheck {
            status: AuditStatus::Error,
            title: format!(
                "{} linii de factură au AccountID invalid sau lipsă",
                bad_sales + bad_purch
            ),
            desc: format!("Facturi afectate: {}", bad_inv_samples.join(", ")),
            action_text: Some("Deschide Facturi".into()),
            action_view: Some(if bad_sales > 0 { "sales" } else { "purchases" }.into()),
            filter_key: Some("q".into()),
            filter_val: Some(first_bad_inv),
        });
    }

    // 2. GL Declared Debit vs Credit
    let gl_decl_diff = round2(gl.declared_debit - gl.declared_credit);
    if gl_decl_diff.abs() < 0.01 {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Echilibru Registru Jurnal (Totaluri Declarate)".into(),
            desc: format!(
                "Total Debit ({:.2}) = Total Credit ({:.2}) {cur}.",
                gl.declared_debit, gl.declared_credit
            ),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Error,
            title: "Dezechilibru în Totalurile Declarate ale Registrului Jurnal".into(),
            desc: format!(
                "Total Debit ({:.2}) ≠ Total Credit ({:.2}). Diferență: {gl_decl_diff:.2} {cur}.",
                gl.declared_debit, gl.declared_credit
            ),
            action_text: Some("Vezi tranzacții neechilibrate".into()),
            action_view: Some("gl-transactions".into()),
            filter_key: Some("unbalanced".into()),
            filter_val: Some("true".into()),
        });
    }

    // 3. Unbalanced GL transactions
    let unbal = gl.transactions.iter().filter(|t| !t.is_balanced).count();
    if unbal == 0 {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Toate notele contabile sunt echilibrate".into(),
            desc: format!(
                "Toate cele {} tranzacții din Registru Jurnal au Debit = Credit.",
                gl.transactions.len()
            ),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Error,
            title: format!("{unbal} tranzacții neechilibrate în Registru Jurnal"),
            desc: "Există note contabile unde suma pe Debit diferă de suma pe Credit.".into(),
            action_text: Some("Filtrează neechilibrate".into()),
            action_view: Some("gl-transactions".into()),
            filter_key: Some("unbalanced".into()),
            filter_val: Some("true".into()),
        });
    }

    // 4. GL Declared vs Calculated
    let diff_d = round2(gl.declared_debit - gl.calc_debit);
    let diff_c = round2(gl.declared_credit - gl.calc_credit);
    if diff_d.abs() < 0.01 && diff_c.abs() < 0.01 {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Concordanță Totaluri Header vs Linii Registru Jurnal".into(),
            desc: format!(
                "Sumele calculate din cele {} linii corespund exact cu antetul GeneralLedgerEntries.",
                gl.lines.len()
            ),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: "Diferență între Totalurile Declarate și Suma Liniilor GL".into(),
            desc: format!("Dif. Debit: {diff_d:.2} | Dif. Credit: {diff_c:.2} {cur}."),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    }

    // 5. Duplicate AccountIDs
    let mut acc_counts: HashMap<&str, usize> = HashMap::new();
    for a in &doc.master_files.accounts {
        *acc_counts.entry(&a.id).or_insert(0) += 1;
    }
    let dups: Vec<String> = acc_counts
        .into_iter()
        .filter(|(_, c)| *c > 1)
        .take(8)
        .map(|(id, c)| format!("{id} (×{c})"))
        .collect();
    if dups.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Plan de Conturi fără coduri duplicate".into(),
            desc: format!(
                "Toate cele {} conturi au AccountID unic.",
                doc.master_files.accounts.len()
            ),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} coduri de cont apar duplicat în Planul de Conturi",
                dups.len()
            ),
            desc: format!("Exemple: {}", dups.join(", ")),
            action_text: Some("Deschide Planul de Conturi".into()),
            action_view: Some("accounts".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // 6. Trial Balance
    let (mut od, mut oc, mut cd, mut cc) = (0.0, 0.0, 0.0, 0.0);
    for a in &doc.master_files.accounts {
        od += a.open_debit;
        oc += a.open_credit;
        cd += a.close_debit;
        cc += a.close_credit;
    }
    let diff_open = round2(od - oc);
    let diff_close = round2(cd - cc);
    if diff_open.abs() < 0.01 && diff_close.abs() < 0.01 {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Balanță de Verificare (Solduri Inițiale și Finale) Echilibrată".into(),
            desc: format!("Sold Inițial: {od:.2} | Sold Final: {cd:.2} {cur}."),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: "Diferență în Balanța de Verificare (Plan de Conturi)".into(),
            desc: format!("Dif. Sold Inițial (D-C): {diff_open:.2} | Dif. Sold Final (D-C): {diff_close:.2} {cur}."),
            action_text: Some("Verifică Planul de Conturi".into()),
            action_view: Some("accounts".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // 7. Official ANAF Nomenclature checks (16.02.2026)
    let mut header_issues = Vec::new();
    if !doc.header.header_comment.is_empty()
        && noms
            .lookup_header_comment(&doc.header.header_comment)
            .is_none()
    {
        header_issues.push(format!(
            "HeaderComment=\"{}\" invalid (așteptat L/T/A/C/NL/NT)",
            doc.header.header_comment
        ));
    }
    if !doc.header.tax_accounting_basis.is_empty()
        && noms
            .lookup_tax_basis(&doc.header.tax_accounting_basis)
            .is_none()
    {
        header_issues.push(format!(
            "TaxAccountingBasis=\"{}\" invalid",
            doc.header.tax_accounting_basis
        ));
    }
    if !doc.header.currency.is_empty() && noms.lookup_currency(&doc.header.currency).is_none() {
        header_issues.push(format!(
            "DefaultCurrencyCode=\"{}\" invalid ISO 4217",
            doc.header.currency
        ));
    }
    if !doc.header.country.is_empty() && noms.lookup_country(&doc.header.country).is_none() {
        header_issues.push(format!(
            "AuditFileCountry=\"{}\" invalid ISO 3166",
            doc.header.country
        ));
    }
    if header_issues.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Ok,
            title: "Coduri Antet conforme cu Nomenclatoarele ANAF (16.02.2026)".into(),
            desc: format!(
                "HeaderComment={}, TaxAccountingBasis={}, Monedă={}, Țară={}.",
                doc.header.header_comment,
                doc.header.tax_accounting_basis,
                doc.header.currency,
                doc.header.country
            ),
            action_text: None,
            action_view: None,
            filter_key: None,
            filter_val: None,
        });
    } else {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} coduri din Antet nu corespund nomenclatoarelor ANAF",
                header_issues.len()
            ),
            desc: header_issues.join("; "),
            action_text: Some("Deschide Antet".into()),
            action_view: Some("header".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // TaxTable validation
    let mut bad_tax = Vec::new();
    let mut inactive_tax = Vec::new();
    for t in &doc.master_files.taxes {
        if t.tax_code.is_empty() {
            continue;
        }
        match noms.lookup_tax_code(&t.tax_code) {
            None => bad_tax.push(t.tax_code.clone()),
            Some((_, true)) => inactive_tax.push(t.tax_code.clone()),
            Some((_, false)) => {}
        }
    }
    if !bad_tax.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} coduri din TaxTable nu se regăsesc în nomenclatorul ANAF TVA/WHT",
                bad_tax.len()
            ),
            desc: format!(
                "Exemple: {}",
                bad_tax
                    .iter()
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            action_text: Some("Deschide Taxe & UM".into()),
            action_view: Some("taxes".into()),
            filter_key: None,
            filter_val: None,
        });
    }
    if !inactive_tax.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} coduri TVA din TaxTable sunt marcate INACTIVE în schema 2026",
                inactive_tax.len()
            ),
            desc: format!(
                "Exemple: {}",
                inactive_tax
                    .iter()
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            action_text: Some("Deschide Taxe & UM".into()),
            action_view: Some("taxes".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // InvoiceType validation
    let mut bad_inv_types: HashMap<String, usize> = HashMap::new();
    for inv in doc
        .source_documents
        .sales_invoices
        .invoices
        .iter()
        .chain(doc.source_documents.purchase_invoices.invoices.iter())
    {
        if !inv.inv_type.is_empty() && noms.lookup_invoice_type(&inv.inv_type).is_none() {
            *bad_inv_types.entry(inv.inv_type.clone()).or_insert(0) += 1;
        }
    }
    if !bad_inv_types.is_empty() {
        let desc = bad_inv_types
            .into_iter()
            .map(|(k, c)| format!("{k} (×{c})"))
            .collect::<Vec<_>>()
            .join(", ");
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: "Tipuri de factură (InvoiceType) nerecunoscute în Nom_Tipuri_facturi".into(),
            desc,
            action_text: Some("Deschide Nomenclatoare".into()),
            action_view: Some("nomenclatures".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // UOM validation
    let bad_uoms: Vec<String> = doc
        .master_files
        .uoms
        .iter()
        .filter(|u| !u.code.is_empty() && noms.lookup_uom(&u.code).is_none())
        .map(|u| u.code.clone())
        .collect();
    if !bad_uoms.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} unități de măsură din UOMTable nu există în nomenclatorul ANAF",
                bad_uoms.len()
            ),
            desc: format!(
                "Exemple: {}",
                bad_uoms
                    .iter()
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            action_text: Some("Deschide Taxe & UM".into()),
            action_view: Some("taxes".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    // NC8 validation
    let bad_nc8: Vec<String> = doc
        .master_files
        .products
        .iter()
        .filter(|p| {
            !p.commodity_code.is_empty()
                && p.commodity_code != "0"
                && p.commodity_code != "00000000"
                && noms.lookup_nc8(&p.commodity_code).is_none()
        })
        .map(|p| format!("{} ({})", p.code, p.commodity_code))
        .collect();
    if !bad_nc8.is_empty() {
        checks.push(AuditCheck {
            status: AuditStatus::Warn,
            title: format!(
                "{} produse au cod NC8 absent din NC8 rev. 2026",
                bad_nc8.len()
            ),
            desc: format!(
                "Exemple: {}",
                bad_nc8
                    .iter()
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            action_text: Some("Deschide Produse".into()),
            action_view: Some("products".into()),
            filter_key: None,
            filter_val: None,
        });
    }

    let issue_count = checks
        .iter()
        .filter(|c| c.status != AuditStatus::Ok)
        .count();

    AuditReport {
        checks,
        issue_count,
    }
}

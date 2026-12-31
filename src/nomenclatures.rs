#![allow(dead_code)]

use flate2::read::GzDecoder;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

const CORE_GZ: &[u8] = include_bytes!("../assets/nomenclatures/core.json.gz");
const UOM_GZ: &[u8] = include_bytes!("../assets/nomenclatures/uom.json.gz");
const NC8_GZ: &[u8] = include_bytes!("../assets/nomenclatures/nc8.json.gz");
const PLANS_GZ: &[u8] = include_bytes!("../assets/nomenclatures/chart_of_accounts.json.gz");

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub code: String,
    pub name_ro: String,
    pub name_en: String,
    pub extra: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct CatalogInfo {
    pub id: String,
    pub title: String,
    pub count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeDesc {
    pub code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub desc_en: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxType {
    pub code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub budget: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Region {
    pub code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Currency {
    pub code: String,
    #[serde(default)]
    pub numeric: String,
    #[serde(default)]
    pub decimals: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub locations: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceType {
    pub code: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub category_en: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub category_ro: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMechanism {
    pub code: String,
    #[serde(default)]
    pub code_padded: String,
    #[serde(default)]
    pub method_code: String,
    #[serde(default)]
    pub method_desc_ro: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub desc_en: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VatCode {
    pub code: String,
    #[serde(default)]
    pub short_code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub rate: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub d300: String,
    #[serde(default)]
    pub inactive: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhtCode {
    pub code: String,
    #[serde(default)]
    pub tax_type: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub legal_basis: String,
    #[serde(default)]
    pub declaration: String,
    #[serde(default)]
    pub rate: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IbanFormat {
    pub country: String,
    #[serde(default)]
    pub length: i32,
    #[serde(default)]
    pub bban_format: String,
    #[serde(default)]
    pub fields: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogActiveItem {
    pub code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub life_years: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UomItem {
    pub code: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nc8Item {
    pub code: String,
    #[serde(default)]
    pub desc_ro: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub su: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountPlan {
    pub name: String,
    #[serde(default)]
    pub sheet: String,
    pub accounts: Vec<CodeDesc>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreData {
    pub source_file: String,
    pub schema_version: String,
    pub header_comments: Vec<CodeDesc>,
    pub tax_accounting_basis: Vec<CodeDesc>,
    pub tax_types: Vec<TaxType>,
    pub budgets: Vec<CodeDesc>,
    pub ro_regions: Vec<Region>,
    pub countries: Vec<CodeDesc>,
    pub currencies: Vec<Currency>,
    pub invoice_types: Vec<InvoiceType>,
    pub payment_methods: Vec<CodeDesc>,
    pub payment_mechanisms: Vec<PaymentMechanism>,
    pub vat_codes: Vec<VatCode>,
    pub wht_codes: Vec<WhtCode>,
    pub stock_movements: Vec<CodeDesc>,
    pub asset_movements: Vec<CodeDesc>,
    pub tax_regimes: Vec<CodeDesc>,
    pub stock_characteristics: Vec<CodeDesc>,
    pub insurance_classes: Vec<CodeDesc>,
    pub iban_formats: Vec<IbanFormat>,
    pub catalog_active: Vec<CatalogActiveItem>,
}

pub struct Store {
    pub core: CoreData,
    pub uoms: Vec<UomItem>,
    pub nc8: Vec<Nc8Item>,
    pub plans: HashMap<String, AccountPlan>,

    header_comment_map: HashMap<String, usize>,
    tax_basis_map: HashMap<String, usize>,
    country_map: HashMap<String, usize>,
    ro_region_map: HashMap<String, usize>,
    currency_map: HashMap<String, usize>,
    invoice_type_map: HashMap<String, usize>,
    pay_method_map: HashMap<String, usize>,
    pay_mech_map: HashMap<String, usize>,
    vat_map: HashMap<String, usize>,
    wht_map: HashMap<String, usize>,
    stock_move_map: HashMap<String, usize>,
    asset_move_map: HashMap<String, usize>,
    uom_map: HashMap<String, usize>,
    nc8_map: HashMap<String, usize>,
    plan_maps: HashMap<String, HashMap<String, usize>>,
}

static STORE: OnceLock<Store> = OnceLock::new();

fn decode_gz<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, String> {
    let mut dec = GzDecoder::new(bytes);
    let mut s = String::new();
    dec.read_to_string(&mut s)
        .map_err(|e| format!("gzip decode error: {e}"))?;
    serde_json::from_str(&s).map_err(|e| format!("json decode error: {e}"))
}

impl Store {
    pub fn global() -> &'static Store {
        STORE.get_or_init(|| Self::load().expect("failed to load embedded ANAF nomenclatures"))
    }

    fn load() -> Result<Self, String> {
        let core: CoreData = decode_gz(CORE_GZ)?;
        let uoms: Vec<UomItem> = decode_gz(UOM_GZ)?;
        let nc8: Vec<Nc8Item> = decode_gz(NC8_GZ)?;
        let plans: HashMap<String, AccountPlan> = decode_gz(PLANS_GZ)?;

        let header_comment_map = core
            .header_comments
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.to_uppercase(), i))
            .collect();
        let tax_basis_map = core
            .tax_accounting_basis
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.to_uppercase(), i))
            .collect();
        let country_map = core
            .countries
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.to_uppercase(), i))
            .collect();
        let ro_region_map = core
            .ro_regions
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.to_uppercase(), i))
            .collect();
        let currency_map = core
            .currencies
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.to_uppercase(), i))
            .collect();
        let invoice_type_map = core
            .invoice_types
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let pay_method_map = core
            .payment_methods
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let mut pay_mech_map = HashMap::new();
        for (i, x) in core.payment_mechanisms.iter().enumerate() {
            pay_mech_map.insert(x.code.clone(), i);
            if !x.code_padded.is_empty() {
                pay_mech_map.insert(x.code_padded.clone(), i);
            }
        }
        let vat_map = core
            .vat_codes
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let wht_map = core
            .wht_codes
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let stock_move_map = core
            .stock_movements
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let asset_move_map = core
            .asset_movements
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let uom_map = uoms
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();
        let nc8_map = nc8
            .iter()
            .enumerate()
            .map(|(i, x)| (x.code.clone(), i))
            .collect();

        let mut plan_maps = HashMap::new();
        for (k, p) in &plans {
            let m = p
                .accounts
                .iter()
                .enumerate()
                .map(|(i, a)| (a.code.clone(), i))
                .collect();
            plan_maps.insert(k.clone(), m);
        }

        Ok(Self {
            core,
            uoms,
            nc8,
            plans,
            header_comment_map,
            tax_basis_map,
            country_map,
            ro_region_map,
            currency_map,
            invoice_type_map,
            pay_method_map,
            pay_mech_map,
            vat_map,
            wht_map,
            stock_move_map,
            asset_move_map,
            uom_map,
            nc8_map,
            plan_maps,
        })
    }

    pub fn lookup_header_comment(&self, code: &str) -> Option<&CodeDesc> {
        self.header_comment_map
            .get(&code.trim().to_uppercase())
            .map(|&i| &self.core.header_comments[i])
    }

    pub fn lookup_tax_basis(&self, code: &str) -> Option<&CodeDesc> {
        self.tax_basis_map
            .get(&code.trim().to_uppercase())
            .map(|&i| &self.core.tax_accounting_basis[i])
    }

    pub fn lookup_country(&self, code: &str) -> Option<&CodeDesc> {
        self.country_map
            .get(&code.trim().to_uppercase())
            .map(|&i| &self.core.countries[i])
    }

    pub fn lookup_ro_region(&self, code: &str) -> Option<&Region> {
        self.ro_region_map
            .get(&code.trim().to_uppercase())
            .map(|&i| &self.core.ro_regions[i])
    }

    pub fn lookup_currency(&self, code: &str) -> Option<&Currency> {
        self.currency_map
            .get(&code.trim().to_uppercase())
            .map(|&i| &self.core.currencies[i])
    }

    pub fn lookup_invoice_type(&self, code: &str) -> Option<&InvoiceType> {
        self.invoice_type_map
            .get(code.trim())
            .map(|&i| &self.core.invoice_types[i])
    }

    pub fn lookup_payment_method(&self, code: &str) -> Option<String> {
        let c = code.trim();
        if let Some(&i) = self.pay_method_map.get(c) {
            return Some(self.core.payment_methods[i].desc_ro.clone());
        }
        if let Some(&i) = self.pay_mech_map.get(c) {
            return Some(self.core.payment_mechanisms[i].desc_ro.clone());
        }
        None
    }

    /// Returns (description, inactive) if valid.
    pub fn lookup_tax_code(&self, code: &str) -> Option<(String, bool)> {
        let c = code.trim();
        if c.is_empty() || c == "000000" || c == "0" {
            return Some(("Fără taxă / Scutit / Neaplicabil".to_string(), false));
        }
        if let Some(&i) = self.vat_map.get(c) {
            let v = &self.core.vat_codes[i];
            return Some((v.desc_ro.clone(), v.inactive));
        }
        if let Some(&i) = self.wht_map.get(c) {
            return Some((self.core.wht_codes[i].desc_ro.clone(), false));
        }
        None
    }

    pub fn lookup_uom(&self, code: &str) -> Option<&UomItem> {
        self.uom_map.get(code.trim()).map(|&i| &self.uoms[i])
    }

    pub fn lookup_nc8(&self, code: &str) -> Option<&Nc8Item> {
        self.nc8_map.get(code.trim()).map(|&i| &self.nc8[i])
    }

    pub fn lookup_stock_movement(&self, code: &str) -> Option<&CodeDesc> {
        self.stock_move_map
            .get(code.trim())
            .map(|&i| &self.core.stock_movements[i])
    }

    pub fn lookup_asset_movement(&self, code: &str) -> Option<&CodeDesc> {
        self.asset_move_map
            .get(code.trim())
            .map(|&i| &self.core.asset_movements[i])
    }

    pub fn lookup_standard_account(&self, basis: &str, code: &str) -> Option<&CodeDesc> {
        let mut b = basis.trim().to_uppercase();
        if b == "ONGE" {
            b = "ONG".to_string();
        }
        if b.is_empty() || !self.plan_maps.contains_key(&b) {
            b = "A".to_string();
        }
        let map = self.plan_maps.get(&b)?;
        let &idx = map.get(code.trim())?;
        self.plans.get(&b).map(|p| &p.accounts[idx])
    }

    pub fn catalogs(&self) -> Vec<CatalogInfo> {
        let mut cats = vec![
            CatalogInfo {
                id: "vat".into(),
                title: "Coduri Taxă TVA (Livrări, Achiziții, Note)".into(),
                count: self.core.vat_codes.len(),
            },
            CatalogInfo {
                id: "wht".into(),
                title: "Coduri Taxă WHT (Reținere la Sursă)".into(),
                count: self.core.wht_codes.len(),
            },
            CatalogInfo {
                id: "tax_types".into(),
                title: "Impozite și Taxe (TAX-IMP)".into(),
                count: self.core.tax_types.len(),
            },
            CatalogInfo {
                id: "invoice_types".into(),
                title: "Tipuri Facturi (EN16931)".into(),
                count: self.core.invoice_types.len(),
            },
            CatalogInfo {
                id: "payment_mechanisms".into(),
                title: "Mecanisme și Metode de Plată".into(),
                count: self.core.payment_mechanisms.len(),
            },
            CatalogInfo {
                id: "uom".into(),
                title: "Unități de Măsură (UM)".into(),
                count: self.uoms.len(),
            },
            CatalogInfo {
                id: "nc8".into(),
                title: "Coduri NC8 / TARIC3 (rev. 2026)".into(),
                count: self.nc8.len(),
            },
            CatalogInfo {
                id: "catalog_active".into(),
                title: "Catalog Active Fixe (HG 2139)".into(),
                count: self.core.catalog_active.len(),
            },
            CatalogInfo {
                id: "stock_movements".into(),
                title: "Mișcări de Stocuri (MovementType)".into(),
                count: self.core.stock_movements.len(),
            },
            CatalogInfo {
                id: "asset_movements".into(),
                title: "Mișcări de Active (AssetTransactionType)".into(),
                count: self.core.asset_movements.len(),
            },
            CatalogInfo {
                id: "header_comments".into(),
                title: "Tip Declarație (HeaderComment)".into(),
                count: self.core.header_comments.len(),
            },
            CatalogInfo {
                id: "tax_basis".into(),
                title: "Bază Contabilă (TaxAccountingBasis)".into(),
                count: self.core.tax_accounting_basis.len(),
            },
            CatalogInfo {
                id: "tax_regimes".into(),
                title: "Regimuri Fiscale".into(),
                count: self.core.tax_regimes.len(),
            },
            CatalogInfo {
                id: "stock_chars".into(),
                title: "Caracteristici Stocuri".into(),
                count: self.core.stock_characteristics.len(),
            },
            CatalogInfo {
                id: "countries".into(),
                title: "Țări (ISO 3166-1 alpha-2)".into(),
                count: self.core.countries.len(),
            },
            CatalogInfo {
                id: "ro_regions".into(),
                title: "Județe România (ISO 3166-2:RO)".into(),
                count: self.core.ro_regions.len(),
            },
            CatalogInfo {
                id: "currencies".into(),
                title: "Valute (ISO 4217)".into(),
                count: self.core.currencies.len(),
            },
            CatalogInfo {
                id: "budgets".into(),
                title: "Categorii de Bugete".into(),
                count: self.core.budgets.len(),
            },
            CatalogInfo {
                id: "insurance_classes".into(),
                title: "Clase de Asigurare".into(),
                count: self.core.insurance_classes.len(),
            },
            CatalogInfo {
                id: "iban_formats".into(),
                title: "Formate IBAN (ISO 13616)".into(),
                count: self.core.iban_formats.len(),
            },
        ];
        let mut keys: Vec<&String> = self.plans.keys().collect();
        keys.sort();
        for k in keys {
            let p = &self.plans[k];
            cats.push(CatalogInfo {
                id: format!("plan:{k}"),
                title: format!("Plan Conturi [{k}] — {}", p.name),
                count: p.accounts.len(),
            });
        }
        cats
    }

    pub fn search(&self, catalog_id: &str, query: &str) -> Vec<CatalogEntry> {
        let q = query.trim().to_lowercase();
        let matches = |parts: &[&str]| -> bool {
            if q.is_empty() {
                return true;
            }
            parts.iter().any(|p| p.to_lowercase().contains(&q))
        };

        let mut out = Vec::new();
        if let Some(plan_key) = catalog_id.strip_prefix("plan:") {
            if let Some(p) = self.plans.get(plan_key) {
                for a in &p.accounts {
                    if matches(&[&a.code, &a.desc_ro, &a.desc_en]) {
                        out.push(CatalogEntry {
                            code: a.code.clone(),
                            name_ro: a.desc_ro.clone(),
                            name_en: a.desc_en.clone(),
                            extra: plan_key.to_string(),
                            status: String::new(),
                        });
                    }
                }
            }
            return out;
        }

        match catalog_id {
            "vat" => {
                for v in &self.core.vat_codes {
                    if matches(&[
                        &v.code,
                        &v.short_code,
                        &v.desc_ro,
                        &v.desc_en,
                        &v.category,
                        &v.rate,
                    ]) {
                        let extra = if v.rate.is_empty() {
                            v.category.clone()
                        } else {
                            format!("{}% | {}", v.rate, v.category)
                        };
                        out.push(CatalogEntry {
                            code: v.code.clone(),
                            name_ro: v.desc_ro.clone(),
                            name_en: v.desc_en.clone(),
                            extra,
                            status: if v.inactive {
                                "Inactiv".into()
                            } else {
                                "Activ".into()
                            },
                        });
                    }
                }
            }
            "wht" => {
                for w in &self.core.wht_codes {
                    if matches(&[&w.code, &w.tax_type, &w.desc_ro, &w.legal_basis, &w.rate]) {
                        out.push(CatalogEntry {
                            code: w.code.clone(),
                            name_ro: w.desc_ro.clone(),
                            name_en: w.legal_basis.clone(),
                            extra: format!("Tip {} | Cotă {}", w.tax_type, w.rate),
                            status: String::new(),
                        });
                    }
                }
            }
            "tax_types" => {
                for t in &self.core.tax_types {
                    if matches(&[&t.code, &t.desc_ro, &t.desc_en]) {
                        out.push(CatalogEntry {
                            code: t.code.clone(),
                            name_ro: t.desc_ro.clone(),
                            name_en: t.desc_en.clone(),
                            extra: format!("Buget {}", t.budget),
                            status: String::new(),
                        });
                    }
                }
            }
            "invoice_types" => {
                for it in &self.core.invoice_types {
                    if matches(&[&it.code, &it.desc_ro, &it.desc_en, &it.category_ro]) {
                        out.push(CatalogEntry {
                            code: it.code.clone(),
                            name_ro: it.desc_ro.clone(),
                            name_en: it.desc_en.clone(),
                            extra: it.category_ro.clone(),
                            status: String::new(),
                        });
                    }
                }
            }
            "payment_mechanisms" => {
                for pm in &self.core.payment_mechanisms {
                    if matches(&[
                        &pm.code,
                        &pm.method_code,
                        &pm.desc_ro,
                        &pm.desc_en,
                        &pm.method_desc_ro,
                    ]) {
                        out.push(CatalogEntry {
                            code: pm.code_padded.clone(),
                            name_ro: pm.desc_ro.clone(),
                            name_en: pm.desc_en.clone(),
                            extra: format!("Metodă: {} ({})", pm.method_code, pm.method_desc_ro),
                            status: String::new(),
                        });
                    }
                }
            }
            "uom" => {
                for u in &self.uoms {
                    if matches(&[&u.code, &u.desc_ro, &u.desc_en]) {
                        out.push(CatalogEntry {
                            code: u.code.clone(),
                            name_ro: u.desc_ro.clone(),
                            name_en: u.desc_en.clone(),
                            extra: u.source.clone(),
                            status: String::new(),
                        });
                    }
                }
            }
            "nc8" => {
                for n in &self.nc8 {
                    if matches(&[&n.code, &n.desc_ro, &n.desc_en]) {
                        out.push(CatalogEntry {
                            code: n.code.clone(),
                            name_ro: n.desc_ro.clone(),
                            name_en: n.desc_en.clone(),
                            extra: n.su.clone(),
                            status: String::new(),
                        });
                    }
                }
            }
            "catalog_active" => {
                for c in &self.core.catalog_active {
                    if matches(&[&c.code, &c.desc_ro, &c.life_years]) {
                        out.push(CatalogEntry {
                            code: c.code.clone(),
                            name_ro: c.desc_ro.clone(),
                            name_en: String::new(),
                            extra: format!("{} ani", c.life_years),
                            status: String::new(),
                        });
                    }
                }
            }
            "stock_movements" => push_code_desc(&self.core.stock_movements, &matches, &mut out),
            "asset_movements" => push_code_desc(&self.core.asset_movements, &matches, &mut out),
            "header_comments" => push_code_desc(&self.core.header_comments, &matches, &mut out),
            "tax_basis" => push_code_desc(&self.core.tax_accounting_basis, &matches, &mut out),
            "tax_regimes" => push_code_desc(&self.core.tax_regimes, &matches, &mut out),
            "stock_chars" => push_code_desc(&self.core.stock_characteristics, &matches, &mut out),
            "countries" => push_code_desc(&self.core.countries, &matches, &mut out),
            "budgets" => push_code_desc(&self.core.budgets, &matches, &mut out),
            "insurance_classes" => push_code_desc(&self.core.insurance_classes, &matches, &mut out),
            "ro_regions" => {
                for r in &self.core.ro_regions {
                    if matches(&[&r.code, &r.desc_ro, &r.category]) {
                        out.push(CatalogEntry {
                            code: r.code.clone(),
                            name_ro: r.desc_ro.clone(),
                            name_en: String::new(),
                            extra: r.category.clone(),
                            status: String::new(),
                        });
                    }
                }
            }
            "currencies" => {
                for c in &self.core.currencies {
                    if matches(&[&c.code, &c.desc_ro, &c.locations, &c.numeric]) {
                        out.push(CatalogEntry {
                            code: c.code.clone(),
                            name_ro: c.desc_ro.clone(),
                            name_en: String::new(),
                            extra: format!("ISO {} | {} zec.", c.numeric, c.decimals),
                            status: String::new(),
                        });
                    }
                }
            }
            "iban_formats" => {
                for f in &self.core.iban_formats {
                    if matches(&[&f.country, &f.bban_format, &f.fields]) {
                        out.push(CatalogEntry {
                            code: f.country.clone(),
                            name_ro: f.fields.clone(),
                            name_en: String::new(),
                            extra: format!("{} car. | {}", f.length, f.bban_format),
                            status: String::new(),
                        });
                    }
                }
            }
            _ => {}
        }
        out
    }
}

fn push_code_desc(
    list: &[CodeDesc],
    matches: &impl Fn(&[&str]) -> bool,
    out: &mut Vec<CatalogEntry>,
) {
    for x in list {
        if matches(&[&x.code, &x.desc_ro, &x.desc_en]) {
            out.push(CatalogEntry {
                code: x.code.clone(),
                name_ro: x.desc_ro.clone(),
                name_en: x.desc_en.clone(),
                extra: String::new(),
                status: String::new(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nomenclatures_load_and_lookups() {
        let s = Store::global();
        assert!(s.core.vat_codes.len() >= 900);
        assert!(s.core.wht_codes.len() >= 150);
        assert!(s.uoms.len() >= 2000);
        assert!(s.nc8.len() >= 9000);
        assert_eq!(s.plans.len(), 10);
        assert!(s.lookup_header_comment("L").is_some());
        assert!(s.lookup_tax_basis("A").is_some());
        assert!(s.lookup_invoice_type("380").is_some());
        assert!(s.lookup_payment_method("03").is_some());
        assert!(s.lookup_currency("RON").is_some());
        assert!(s.lookup_country("RO").is_some());
        assert!(s.lookup_ro_region("RO-B").is_some());
        assert!(s.lookup_stock_movement("10").is_some());
        assert!(s.lookup_asset_movement("10").is_some());
        assert!(s.lookup_standard_account("A", "4111").is_some());
        assert!(!s.search("vat", "310301").is_empty());
        assert!(s.catalogs().len() >= 25);
    }
}

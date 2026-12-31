use crate::nomenclatures::{CatalogEntry, Store};
use crate::saft::{AuditStatus, Document, UndoAction, is_valid_account_id};
use crate::ui::assets::{APP_ICON_64_PATH, APP_ICON_128_PATH, AppAssets};
use crate::ui::background::render_grid_background;
use crate::ui::text_input::{TextInput, TextInputEvent};
use crate::ui::theme::{
    EDIT_DISCLAIMER, LEGAL_TERMS_TEXT, Palette, XML_SCHEMA_VERSION, XML_SUPPORT_DATE,
};
use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Render, SharedString, Window, WindowAppearance, WindowBounds, WindowOptions, div, img,
    prelude::*, px, size, uniform_list,
};
use gpui_platform::application;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub no_interactive: bool,
    pub initial_file: Option<PathBuf>,
    pub output_file: Option<PathBuf>,
    pub read_only: bool,
}

struct TreeBranch {
    id: &'static str,
    label: &'static str,
    leaves: &'static [(&'static str, &'static str)],
}

const NAV_TREE: &[TreeBranch] = &[
    TreeBranch {
        id: "grp:overview",
        label: "Prezentare",
        leaves: &[
            ("dashboard", "Sumar & Audit"),
            ("header", "Antet Declarație"),
            ("changelog", "Istoric Modificări"),
        ],
    },
    TreeBranch {
        id: "grp:master",
        label: "MasterFiles (Nomenclatoare)",
        leaves: &[
            ("accounts", "Plan de Conturi"),
            ("customers", "Clienți"),
            ("suppliers", "Furnizori"),
            ("products", "Produse"),
            ("taxes", "Taxe & UM"),
            ("taxonomies", "Taxonomii"),
            ("analysis_moves", "Analiză & Tipuri Mișcări"),
            ("physical_stock", "Stocuri Fizice"),
            ("owners", "Proprietari"),
            ("assets", "Active (Imobilizări)"),
        ],
    },
    TreeBranch {
        id: "grp:accounting",
        label: "Contabilitate",
        leaves: &[
            ("gl-transactions", "Registru Jurnal"),
            ("gl-lines", "Linii Contabile"),
        ],
    },
    TreeBranch {
        id: "grp:docs",
        label: "Documente Sursă",
        leaves: &[
            ("sales", "Facturi Vânzare"),
            ("purchases", "Facturi Achiziție"),
            ("payments", "Plăți & Încasări"),
            ("stock-movements", "Mișcări de Bunuri"),
            ("asset-txs", "Tranzacții Active"),
        ],
    },
    TreeBranch {
        id: "grp:ref",
        label: "Referință ANAF",
        leaves: &[("nomenclatures", "Nomenclatoare ANAF")],
    },
];

fn view_title(id: &str) -> &'static str {
    match id {
        "dashboard" => "Sumar & Audit",
        "header" => "Antet Declarație (Header)",
        "changelog" => "Istoric Modificări (Changelog)",
        "accounts" => "Plan de Conturi",
        "customers" => "Clienți",
        "suppliers" => "Furnizori",
        "products" => "Produse",
        "taxes" => "Taxe & Unități de Măsură",
        "taxonomies" => "Taxonomii",
        "analysis_moves" => "Tipuri Analiză & Mișcări",
        "physical_stock" => "Stocuri Fizice (PhysicalStock)",
        "owners" => "Proprietari (Owners)",
        "assets" => "Active / Imobilizări (Assets)",
        "gl-transactions" => "Registru Jurnal (Tranzacții)",
        "gl-lines" => "Linii Contabile (Registru Jurnal)",
        "sales" => "Facturi Vânzare",
        "purchases" => "Facturi Achiziție",
        "payments" => "Plăți & Încasări",
        "stock-movements" => "Mișcări de Bunuri (MovementOfGoods)",
        "asset-txs" => "Tranzacții Active (AssetTransactions)",
        "nomenclatures" => "Nomenclatoare ANAF (16.02.2026)",
        _ => "D406-Viewer",
    }
}

#[derive(Debug, Clone)]
enum EditTarget {
    Header,
    Account(usize),
    Partner {
        is_customer: bool,
        idx: usize,
    },
    Product(usize),
    Tax(usize),
    Uom(usize),
    Transaction(usize),
    GlLine(usize),
    Invoice {
        is_sales: bool,
        idx: usize,
    },
    InvoiceLine {
        is_sales: bool,
        inv_idx: usize,
        line_idx: usize,
    },
    Payment(usize),
    PaymentLine {
        pay_idx: usize,
        line_idx: usize,
    },
}

struct EditField {
    label: String,
    key: String,
    original: String,
    hint: String,
    input: Entity<TextInput>,
}

struct EditModal {
    title: String,
    subtitle: String,
    target: EditTarget,
    fields: Vec<EditField>,
    sub_items: Vec<(String, EditTarget)>,
    pending_close_diffs: Option<Vec<(String, String, String)>>,
}

struct SaveConflictModal {
    target_path: PathBuf,
    original_path: Option<PathBuf>,
    rename_input: Entity<TextInput>,
}

pub struct D406App {
    cfg: AppConfig,
    doc: Option<Document>,
    view: String,
    edit_mode: bool,
    dark_theme: bool,
    manual_theme_override: bool,
    expanded_branches: HashSet<String>,

    // Filters
    search_input: Entity<TextInput>,
    search_query: String,
    non_zero_only: bool,
    unbalanced_only: bool,
    tax_tab_uom: bool,
    analysis_tab_moves: bool,
    selected_catalog_idx: usize,
    nom_results: Vec<CatalogEntry>,

    // Modals & status
    edit_modal: Option<EditModal>,
    save_conflict_modal: Option<SaveConflictModal>,
    show_legal_modal: bool,
    show_settings_menu: bool,
    status_toast: Option<(String, bool)>, // (msg, is_error)
    saved_head_id: u64,
    saved_edit_len: usize,
    anim_start: Instant,

    root_focus: FocusHandle,
}

impl Focusable for D406App {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.root_focus.clone()
    }
}

impl D406App {
    fn new(
        cfg: AppConfig,
        initial_doc: Option<Document>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut expanded = HashSet::new();
        for b in NAV_TREE {
            expanded.insert(b.id.to_string());
        }
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let search_input = cx.new(|cx| TextInput::new(cx, "", "Caută...", dark));
        cx.subscribe(&search_input, |this, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(val) = ev {
                this.search_query = val.clone();
                if this.view == "nomenclatures" {
                    this.refresh_nom_results();
                }
                cx.notify();
            }
        })
        .detach();

        cx.observe_window_appearance(window, |this, window, cx| {
            if !this.manual_theme_override {
                let sys_dark = matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
                if this.dark_theme != sys_dark {
                    this.dark_theme = sys_dark;
                    this.search_input
                        .update(cx, |inp, cx| inp.set_dark(sys_dark, cx));
                    cx.notify();
                }
            }
        })
        .detach();

        let noms = Store::global();
        let nom_results = noms
            .catalogs()
            .first()
            .map(|c| noms.search(&c.id, ""))
            .unwrap_or_default();

        let mut app = Self {
            edit_mode: !cfg.read_only,
            cfg,
            doc: initial_doc,
            view: "dashboard".to_string(),
            dark_theme: dark,
            manual_theme_override: false,
            expanded_branches: expanded,
            search_input,
            search_query: String::new(),
            non_zero_only: false,
            unbalanced_only: false,
            tax_tab_uom: false,
            analysis_tab_moves: false,
            selected_catalog_idx: 0,
            nom_results,
            edit_modal: None,
            save_conflict_modal: None,
            show_legal_modal: false,
            show_settings_menu: false,
            status_toast: None,
            saved_head_id: 0,
            saved_edit_len: 0,
            anim_start: Instant::now(),
            root_focus: cx.focus_handle(),
        };
        app.mark_saved();
        app
    }

    fn mark_saved(&mut self) {
        if let Some(d) = &self.doc {
            self.saved_edit_len = d.changelog.len();
            self.saved_head_id = d.changelog.first().map(|c| c.id).unwrap_or(0);
        } else {
            self.saved_edit_len = 0;
            self.saved_head_id = 0;
        }
    }

    fn is_dirty(&self) -> bool {
        let Some(d) = &self.doc else { return false };
        let cur_len = d.changelog.len();
        let cur_head = d.changelog.first().map(|c| c.id).unwrap_or(0);
        cur_len != self.saved_edit_len || cur_head != self.saved_head_id
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool, cx: &mut Context<Self>) {
        self.status_toast = Some((msg.into(), is_error));
        cx.notify();
    }

    fn set_view(&mut self, view: &str, cx: &mut Context<Self>) {
        if self.doc.is_none() && view != "nomenclatures" {
            return;
        }
        self.view = view.to_string();
        self.search_query.clear();
        self.search_input
            .update(cx, |inp, cx| inp.set_value("", cx));
        for br in NAV_TREE {
            if br.leaves.iter().any(|(id, _)| *id == view) {
                self.expanded_branches.insert(br.id.to_string());
            }
        }
        if view == "nomenclatures" {
            self.refresh_nom_results();
        }
        cx.notify();
    }

    fn refresh_nom_results(&mut self) {
        let noms = Store::global();
        let cats = noms.catalogs();
        if let Some(cat) = cats.get(self.selected_catalog_idx) {
            self.nom_results = noms.search(&cat.id, &self.search_query);
        }
    }

    fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        if self.cfg.no_interactive {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SAF-T D406 XML", &["xml", "XML"])
            .pick_file()
        {
            self.load_file_path(path, cx);
        }
    }

    fn load_file_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.cfg.no_interactive {
            return;
        }
        match Document::load_file(&path, Store::global()) {
            Ok(doc) => {
                let name = doc.file_name.clone();
                self.doc = Some(doc);
                self.mark_saved();
                self.edit_modal = None;
                self.set_view("dashboard", cx);
                self.set_toast(format!("Încărcat: {name}"), false, cx);
            }
            Err(e) => self.set_toast(e, true, cx),
        }
    }

    fn default_edited_path(original: &std::path::Path) -> PathBuf {
        let parent = original
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let stem = original
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "D406".to_string());
        let ext = original
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "xml".to_string());
        let new_stem = if stem.ends_with("_editat") {
            stem
        } else {
            format!("{stem}_editat")
        };
        parent.join(format!("{new_stem}.{ext}"))
    }

    fn suggest_unique_filename(target: &std::path::Path) -> String {
        let parent = target.parent().unwrap_or_else(|| std::path::Path::new("."));
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "D406_editat".to_string());
        let ext = target
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "xml".to_string());
        for i in 2..=999 {
            let candidate = format!("{stem}_{i}.{ext}");
            if !parent.join(&candidate).exists() {
                return candidate;
            }
        }
        format!("{stem}_nou.{ext}")
    }

    fn write_doc_to_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let Some(doc) = &self.doc else { return };
        if let Some(orig) = &doc.file_path {
            if orig == path {
                self.set_toast(
                    "Nu este permisă suprascrierea fișierului original! Alege un alt nume.",
                    true,
                    cx,
                );
                return;
            }
        }
        match doc.save_to_file(path) {
            Ok(()) => {
                self.mark_saved();
                self.save_conflict_modal = None;
                let fname = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                self.set_toast(format!("XML salvat: {fname}"), false, cx);
            }
            Err(e) => self.set_toast(e, true, cx),
        }
    }

    fn save_current_xml(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = &self.doc else { return };
        let orig_path = doc.file_path.clone();

        // Compute safe output path that NEVER overwrites the original file
        let target = match (&self.cfg.output_file, &orig_path) {
            (Some(out), Some(orig)) if out != orig => Some(out.clone()),
            (Some(out), None) => Some(out.clone()),
            (_, Some(orig)) => Some(Self::default_edited_path(orig)),
            (None, None) => None,
        };

        let Some(path) = target else {
            self.save_as_dialog(cx);
            return;
        };

        if path.exists() {
            let suggested = Self::suggest_unique_filename(&path);
            let dark = self.dark_theme;
            let rename_input =
                cx.new(|cx| TextInput::new(cx, suggested, "Nume fișier nou (.xml)", dark));
            self.save_conflict_modal = Some(SaveConflictModal {
                target_path: path,
                original_path: orig_path,
                rename_input,
            });
            cx.notify();
            return;
        }

        self.write_doc_to_path(&path, cx);
    }

    fn request_close_edit_modal(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = &mut self.edit_modal else {
            return;
        };
        if !self.edit_mode {
            self.edit_modal = None;
            cx.notify();
            return;
        }
        let mut diffs = Vec::new();
        for f in &modal.fields {
            let cur = f.input.read(cx).value.trim().to_string();
            if cur != f.original {
                diffs.push((f.label.clone(), f.original.clone(), cur));
            }
        }
        if diffs.is_empty() {
            self.edit_modal = None;
        } else {
            modal.pending_close_diffs = Some(diffs);
        }
        cx.notify();
    }

    fn save_as_dialog(&mut self, cx: &mut Context<Self>) {
        if self.cfg.no_interactive {
            return;
        }
        let Some(doc) = &self.doc else { return };
        let base = doc
            .file_name
            .strip_suffix(".xml")
            .or_else(|| doc.file_name.strip_suffix(".XML"))
            .unwrap_or(&doc.file_name);
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{base}_editat.xml"))
            .add_filter("XML", &["xml"])
            .save_file()
        {
            self.write_doc_to_path(&path, cx);
        }
    }

    fn export_csv(
        &mut self,
        default_name: &str,
        headers: &[&str],
        rows: Vec<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let res = (|| -> Result<(), String> {
            let mut f = File::create(&path).map_err(|e| e.to_string())?;
            f.write_all(&[0xEF, 0xBB, 0xBF])
                .map_err(|e| e.to_string())?;
            let mut wtr = csv::Writer::from_writer(f);
            wtr.write_record(headers).map_err(|e| e.to_string())?;
            for r in rows {
                wtr.write_record(&r).map_err(|e| e.to_string())?;
            }
            wtr.flush().map_err(|e| e.to_string())?;
            Ok(())
        })();
        match res {
            Ok(()) => self.set_toast(format!("CSV exportat: {}", path.display()), false, cx),
            Err(e) => self.set_toast(format!("Eroare export CSV: {e}"), true, cx),
        }
    }

    fn nav_count(&self, id: &str) -> usize {
        let Some(d) = &self.doc else { return 0 };
        match id {
            "dashboard" => d.audit.issue_count,
            "changelog" => d.changelog.len(),
            "accounts" => d.master_files.accounts.len(),
            "customers" => d.master_files.customers.len(),
            "suppliers" => d.master_files.suppliers.len(),
            "products" => d.master_files.products.len(),
            "taxes" => d.master_files.taxes.len() + d.master_files.uoms.len(),
            "taxonomies" => d.master_files.taxonomies.len(),
            "analysis_moves" => {
                d.master_files.analysis_types.len() + d.master_files.movement_types.len()
            }
            "physical_stock" => d.master_files.physical_stock.len(),
            "owners" => d.master_files.owners.len(),
            "assets" => d.master_files.assets.len(),
            "gl-transactions" => d.general_ledger.transactions.len(),
            "gl-lines" => d.general_ledger.lines.len(),
            "sales" => d.source_documents.sales_invoices.invoices.len(),
            "purchases" => d.source_documents.purchase_invoices.invoices.len(),
            "payments" => d.source_documents.payments.payments.len(),
            "stock-movements" => d.source_documents.movement_of_goods.movements.len(),
            "asset-txs" => d.source_documents.asset_transactions.transactions.len(),
            _ => 0,
        }
    }

    fn open_edit_modal(&mut self, target: EditTarget, cx: &mut Context<Self>) {
        let Some(d) = &self.doc else { return };
        let noms = Store::global();
        let dark = self.dark_theme;
        let ro = !self.edit_mode;

        let mk = |cx: &mut Context<Self>,
                  label: &str,
                  key: &str,
                  val: &str,
                  hint: String|
         -> EditField {
            let input = cx.new(|cx| {
                let mut t = TextInput::new(cx, val.to_string(), "", dark);
                t.disabled = ro;
                t
            });
            EditField {
                label: label.to_string(),
                key: key.to_string(),
                original: val.to_string(),
                hint,
                input,
            }
        };

        let modal = match target.clone() {
            EditTarget::Header => {
                let h = &d.header;
                let c = &h.company;
                EditModal {
                    title: "Editare Antet Declarație (Header)".into(),
                    subtitle: "Modificările actualizează direct arborele XML SAF-T".into(),
                    target,
                    fields: vec![
                        mk(
                            cx,
                            "Denumire Companie",
                            "company.name",
                            &c.name,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "CUI / Cod Înregistrare",
                            "company.cui",
                            &c.cui,
                            String::new(),
                        ),
                        mk(cx, "Oraș", "company.addr.city", &c.city, String::new()),
                        mk(
                            cx,
                            "Țară Companie",
                            "company.addr.country",
                            &c.country,
                            String::new(),
                        ),
                        mk(cx, "IBAN Principal", "company.iban", &c.iban, String::new()),
                        mk(
                            cx,
                            "Început Perioadă",
                            "periodStart",
                            &h.period_start,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sfârșit Perioadă",
                            "periodEnd",
                            &h.period_end,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Tip Declarație (HeaderComment)",
                            "headerComment",
                            &h.header_comment,
                            noms.lookup_header_comment(&h.header_comment)
                                .map(|x| x.desc_ro.clone())
                                .unwrap_or_default(),
                        ),
                        mk(
                            cx,
                            "Bază Contabilă (TaxAccountingBasis)",
                            "taxAccountingBasis",
                            &h.tax_accounting_basis,
                            noms.lookup_tax_basis(&h.tax_accounting_basis)
                                .map(|x| x.desc_ro.clone())
                                .unwrap_or_default(),
                        ),
                        mk(
                            cx,
                            "Entitate Fiscală (TaxEntity)",
                            "taxEntity",
                            &h.tax_entity,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Monedă Implicită",
                            "currency",
                            &h.currency,
                            noms.lookup_currency(&h.currency)
                                .map(|x| x.desc_ro.clone())
                                .unwrap_or_default(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Account(idx) => {
                let a = &d.master_files.accounts[idx];
                let hint = noms
                    .lookup_standard_account(&d.header.tax_accounting_basis, &a.id)
                    .map(|s| {
                        format!(
                            "Plan ANAF [{}]: {}",
                            d.header.tax_accounting_basis, s.desc_ro
                        )
                    })
                    .unwrap_or_else(|| "Fără corespondent direct în planul ANAF".into());
                EditModal {
                    title: format!("Cont {}", a.id),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "AccountID", "id", &a.id, String::new()),
                        mk(
                            cx,
                            "Denumire Cont",
                            "description",
                            &a.description,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "StandardAccountID",
                            "standardId",
                            &a.standard_acc_id,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Tip (Activ/Pasiv/Bifunctional)",
                            "type",
                            &a.acc_type,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Inițial Debit",
                            "openDebit",
                            &format!("{:.2}", a.open_debit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Inițial Credit",
                            "openCredit",
                            &format!("{:.2}", a.open_credit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Final Debit",
                            "closeDebit",
                            &format!("{:.2}", a.close_debit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Final Credit",
                            "closeCredit",
                            &format!("{:.2}", a.close_credit),
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Partner { is_customer, idx } => {
                let p = if is_customer {
                    &d.master_files.customers[idx]
                } else {
                    &d.master_files.suppliers[idx]
                };
                EditModal {
                    title: format!(
                        "{}: {}",
                        if is_customer { "Client" } else { "Furnizor" },
                        p.name
                    ),
                    subtitle: format!("ID / CUI: {}", p.id),
                    target,
                    fields: vec![
                        mk(cx, "ID / CUI", "id", &p.id, String::new()),
                        mk(cx, "Denumire", "name", &p.name, String::new()),
                        mk(cx, "Oraș", "city", &p.city, String::new()),
                        mk(cx, "Țară (ISO)", "country", &p.country, String::new()),
                        mk(
                            cx,
                            "Cont Contabil",
                            "accountId",
                            &p.account_id,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Inițial D",
                            "openDebit",
                            &format!("{:.2}", p.open_debit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Inițial C",
                            "openCredit",
                            &format!("{:.2}", p.open_credit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Final D",
                            "closeDebit",
                            &format!("{:.2}", p.close_debit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Sold Final C",
                            "closeCredit",
                            &format!("{:.2}", p.close_credit),
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Product(idx) => {
                let p = &d.master_files.products[idx];
                let nc_hint = noms
                    .lookup_nc8(&p.commodity_code)
                    .map(|n| n.desc_ro.clone())
                    .unwrap_or_default();
                EditModal {
                    title: format!("Produs {}", p.code),
                    subtitle: nc_hint.clone(),
                    target,
                    fields: vec![
                        mk(cx, "Cod Produs", "code", &p.code, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &p.description,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Cod NC8 (ProductCommodityCode)",
                            "commodityCode",
                            &p.commodity_code,
                            nc_hint,
                        ),
                        mk(cx, "UM Bază", "uomBase", &p.uom_base, String::new()),
                        mk(
                            cx,
                            "UM Standard",
                            "uomStandard",
                            &p.uom_standard,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Factor Conversie",
                            "conversionFactor",
                            &p.conversion_factor,
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Tax(idx) => {
                let t = &d.master_files.taxes[idx];
                let hint = noms
                    .lookup_tax_code(&t.tax_code)
                    .map(|(desc, inact)| {
                        if inact {
                            format!("[INACTIV] {desc}")
                        } else {
                            desc
                        }
                    })
                    .unwrap_or_else(|| "⚠ Necunoscut în nomenclatorul ANAF".into());
                EditModal {
                    title: format!("Taxă {}", t.tax_code),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "TaxType", "taxType", &t.tax_type, String::new()),
                        mk(cx, "TaxCode", "taxCode", &t.tax_code, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &t.description,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Procent (%)",
                            "percentage",
                            &format!("{:.2}", t.percentage),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "BaseRate",
                            "baseRate",
                            &format!("{:.4}", t.base_rate),
                            String::new(),
                        ),
                        mk(cx, "Țară", "country", &t.country, String::new()),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Uom(idx) => {
                let u = &d.master_files.uoms[idx];
                let hint = noms
                    .lookup_uom(&u.code)
                    .map(|x| x.desc_ro.clone())
                    .unwrap_or_default();
                EditModal {
                    title: format!("Unitate de Măsură {}", u.code),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "UnitOfMeasure", "code", &u.code, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &u.description,
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Transaction(idx) => {
                let tx = &d.general_ledger.transactions[idx];
                let subs = tx
                    .line_indices
                    .iter()
                    .map(|&li| {
                        let l = &d.general_ledger.lines[li];
                        (
                            format!(
                                "Cont {} | {} | D: {:.2} | C: {:.2} | TVA: {}",
                                l.account_id, l.description, l.debit, l.credit, l.tax_code
                            ),
                            EditTarget::GlLine(li),
                        )
                    })
                    .collect();
                EditModal {
                    title: format!("Notă Contabilă {}", tx.id),
                    subtitle: format!(
                        "Jurnal {} | Debit: {:.2} | Credit: {:.2}",
                        tx.journal_id, tx.total_debit, tx.total_credit
                    ),
                    target,
                    fields: vec![
                        mk(cx, "ID Tranzacție", "id", &tx.id, String::new()),
                        mk(cx, "Dată Tranzacție", "date", &tx.date, String::new()),
                        mk(cx, "Dată GL Posting", "glDate", &tx.gl_date, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &tx.description,
                            String::new(),
                        ),
                    ],
                    sub_items: subs,
                    pending_close_diffs: None,
                }
            }
            EditTarget::GlLine(idx) => {
                let l = &d.general_ledger.lines[idx];
                let hint = noms
                    .lookup_tax_code(&l.tax_code)
                    .map(|(desc, _)| format!("Cod Taxă ANAF: {desc}"))
                    .unwrap_or_default();
                EditModal {
                    title: format!("Linie Contabilă — Notă {}", l.transaction_id),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "AccountID", "accountId", &l.account_id, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &l.description,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Debit",
                            "debit",
                            &format!("{:.2}", l.debit),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Credit",
                            "credit",
                            &format!("{:.2}", l.credit),
                            String::new(),
                        ),
                        mk(cx, "Cod Taxă", "taxCode", &l.tax_code, String::new()),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Invoice { is_sales, idx } => {
                let inv = if is_sales {
                    &d.source_documents.sales_invoices.invoices[idx]
                } else {
                    &d.source_documents.purchase_invoices.invoices[idx]
                };
                let type_hint = noms
                    .lookup_invoice_type(&inv.inv_type)
                    .map(|t| format!("Tip {}: {}", t.code, t.desc_ro))
                    .unwrap_or_default();
                let subs = inv
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(li, l)| {
                        (
                            format!(
                                "#{} | Cont {} | {} | Net: {:.2} | TVA: {:.2} ({})",
                                l.line_number,
                                l.account_id,
                                l.description,
                                l.amount,
                                l.tax_amount,
                                l.tax_code
                            ),
                            EditTarget::InvoiceLine {
                                is_sales,
                                inv_idx: idx,
                                line_idx: li,
                            },
                        )
                    })
                    .collect();
                EditModal {
                    title: format!("Factură {} ({})", inv.invoice_no, inv.partner_name),
                    subtitle: format!(
                        "Net: {:.2} | TVA: {:.2} | Brut: {:.2} {} | {}",
                        inv.net, inv.tax, inv.gross, inv.currency, type_hint
                    ),
                    target,
                    fields: vec![
                        mk(
                            cx,
                            "Nr. Factură",
                            "invoiceNo",
                            &inv.invoice_no,
                            String::new(),
                        ),
                        mk(cx, "Dată Factură", "date", &inv.date, String::new()),
                        mk(
                            cx,
                            "Cont Antet",
                            "accountId",
                            &inv.account_id,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Tip Factură (EN16931)",
                            "type",
                            &inv.inv_type,
                            type_hint,
                        ),
                        mk(
                            cx,
                            "ID Partener",
                            "partnerId",
                            &inv.partner_id,
                            String::new(),
                        ),
                    ],
                    sub_items: subs,
                    pending_close_diffs: None,
                }
            }
            EditTarget::InvoiceLine {
                is_sales,
                inv_idx,
                line_idx,
            } => {
                let inv = if is_sales {
                    &d.source_documents.sales_invoices.invoices[inv_idx]
                } else {
                    &d.source_documents.purchase_invoices.invoices[inv_idx]
                };
                let l = &inv.lines[line_idx];
                let hint = noms
                    .lookup_tax_code(&l.tax_code)
                    .map(|(d, _)| d)
                    .unwrap_or_default();
                EditModal {
                    title: format!("Factură {} · Linia {}", inv.invoice_no, l.line_number),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "AccountID", "accountId", &l.account_id, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &l.description,
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Cantitate",
                            "quantity",
                            &format!("{:.4}", l.quantity),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Preț Unitar",
                            "unitPrice",
                            &format!("{:.2}", l.unit_price),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Valoare Netă",
                            "amount",
                            &format!("{:.2}", l.amount),
                            String::new(),
                        ),
                        mk(
                            cx,
                            "Valoare TVA",
                            "taxAmount",
                            &format!("{:.2}", l.tax_amount),
                            String::new(),
                        ),
                        mk(cx, "Debit/Credit (D/C)", "dc", &l.dc, String::new()),
                        mk(
                            cx,
                            "Cod TVA (TaxCode)",
                            "taxCode",
                            &l.tax_code,
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
            EditTarget::Payment(idx) => {
                let p = &d.source_documents.payments.payments[idx];
                let hint = noms.lookup_payment_method(&p.method).unwrap_or_default();
                let subs = p
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(li, l)| {
                        (
                            format!(
                                "Linia {} | Cont {} | {} | {:.2} {}",
                                l.line_number, l.account_id, l.dc, l.amount, l.currency
                            ),
                            EditTarget::PaymentLine {
                                pay_idx: idx,
                                line_idx: li,
                            },
                        )
                    })
                    .collect();
                EditModal {
                    title: format!("Plată {}", p.ref_no),
                    subtitle: hint,
                    target,
                    fields: vec![
                        mk(cx, "Referință", "refNo", &p.ref_no, String::new()),
                        mk(cx, "Dată", "date", &p.date, String::new()),
                        mk(cx, "Metodă Plată", "method", &p.method, String::new()),
                        mk(
                            cx,
                            "Descriere",
                            "description",
                            &p.description,
                            String::new(),
                        ),
                    ],
                    sub_items: subs,
                    pending_close_diffs: None,
                }
            }
            EditTarget::PaymentLine { pay_idx, line_idx } => {
                let p = &d.source_documents.payments.payments[pay_idx];
                let l = &p.lines[line_idx];
                EditModal {
                    title: format!("Plată {} · Linia {}", p.ref_no, l.line_number),
                    subtitle: String::new(),
                    target,
                    fields: vec![
                        mk(cx, "AccountID", "accountId", &l.account_id, String::new()),
                        mk(cx, "D/C", "dc", &l.dc, String::new()),
                        mk(
                            cx,
                            "Sumă",
                            "amount",
                            &format!("{:.2}", l.amount),
                            String::new(),
                        ),
                    ],
                    sub_items: Vec::new(),
                    pending_close_diffs: None,
                }
            }
        };

        self.edit_modal = Some(modal);
        cx.notify();
    }

    fn apply_edit_modal(&mut self, cx: &mut Context<Self>) {
        if !self.edit_mode {
            self.edit_modal = None;
            cx.notify();
            return;
        }
        let Some(modal) = self.edit_modal.take() else {
            return;
        };
        let Some(doc) = &mut self.doc else { return };
        let noms = Store::global();
        let mut changed = 0usize;

        for f in modal.fields {
            let new_val = f.input.read(cx).value.trim().to_string();
            if new_val == f.original {
                continue;
            }
            changed += 1;
            let old_val = f.original;
            match &modal.target {
                EditTarget::Header => {
                    doc.update_header_field(&f.key, &new_val, noms);
                    doc.record_change(
                        "Antet Declarație",
                        "Header",
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Header {
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Account(idx) => {
                    let t = format!("Cont {}", doc.master_files.accounts[*idx].id);
                    doc.update_account_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Plan de Conturi",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Account {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Partner { is_customer, idx } => {
                    let sec = if *is_customer {
                        "Clienți"
                    } else {
                        "Furnizori"
                    };
                    let t = if *is_customer {
                        doc.master_files.customers[*idx].name.clone()
                    } else {
                        doc.master_files.suppliers[*idx].name.clone()
                    };
                    doc.update_partner_field(*is_customer, *idx, &f.key, &new_val, noms);
                    doc.record_change(
                        sec,
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Partner {
                            is_customer: *is_customer,
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Product(idx) => {
                    let t = format!("Produs {}", doc.master_files.products[*idx].code);
                    doc.update_product_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Produse",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Product {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Tax(idx) => {
                    let t = format!("Taxă {}", doc.master_files.taxes[*idx].tax_code);
                    doc.update_tax_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Taxe & UM",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Tax {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Uom(idx) => {
                    let t = format!("UM {}", doc.master_files.uoms[*idx].code);
                    doc.update_uom_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Taxe & UM",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Uom {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Transaction(idx) => {
                    let t = format!("Notă {}", doc.general_ledger.transactions[*idx].id);
                    doc.update_transaction_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Registru Jurnal",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Transaction {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::GlLine(idx) => {
                    let t = format!(
                        "Notă {} · Rec {}",
                        doc.general_ledger.lines[*idx].transaction_id,
                        doc.general_ledger.lines[*idx].record_id
                    );
                    doc.update_gl_line_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Linii Contabile",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::GlLine {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Invoice { is_sales, idx } => {
                    let sec = if *is_sales {
                        "Facturi Vânzare"
                    } else {
                        "Facturi Achiziție"
                    };
                    let no = if *is_sales {
                        doc.source_documents.sales_invoices.invoices[*idx]
                            .invoice_no
                            .clone()
                    } else {
                        doc.source_documents.purchase_invoices.invoices[*idx]
                            .invoice_no
                            .clone()
                    };
                    doc.update_invoice_field(*is_sales, *idx, &f.key, &new_val, noms);
                    doc.record_change(
                        sec,
                        &format!("Factură {no}"),
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Invoice {
                            is_sales: *is_sales,
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::InvoiceLine {
                    is_sales,
                    inv_idx,
                    line_idx,
                } => {
                    let sec = if *is_sales {
                        "Facturi Vânzare"
                    } else {
                        "Facturi Achiziție"
                    };
                    let no = if *is_sales {
                        doc.source_documents.sales_invoices.invoices[*inv_idx]
                            .invoice_no
                            .clone()
                    } else {
                        doc.source_documents.purchase_invoices.invoices[*inv_idx]
                            .invoice_no
                            .clone()
                    };
                    doc.update_invoice_line_field(
                        *is_sales, *inv_idx, *line_idx, &f.key, &new_val, noms,
                    );
                    doc.record_change(
                        sec,
                        &format!("Factură {no} · Linia {}", line_idx + 1),
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::InvoiceLine {
                            is_sales: *is_sales,
                            inv_idx: *inv_idx,
                            line_idx: *line_idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::Payment(idx) => {
                    let t = format!(
                        "Plată {}",
                        doc.source_documents.payments.payments[*idx].ref_no
                    );
                    doc.update_payment_field(*idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Plăți & Încasări",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::Payment {
                            idx: *idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
                EditTarget::PaymentLine { pay_idx, line_idx } => {
                    let t = format!(
                        "Plată {} · Linia {}",
                        doc.source_documents.payments.payments[*pay_idx].ref_no,
                        line_idx + 1
                    );
                    doc.update_payment_line_field(*pay_idx, *line_idx, &f.key, &new_val, noms);
                    doc.record_change(
                        "Plăți & Încasări",
                        &t,
                        &f.label,
                        old_val.clone(),
                        new_val,
                        UndoAction::PaymentLine {
                            pay_idx: *pay_idx,
                            line_idx: *line_idx,
                            field: f.key,
                            value: old_val,
                        },
                    );
                }
            }
        }
        if changed > 0 {
            self.set_toast(format!("{changed} câmpuri actualizate în XML."), false, cx);
        }
        cx.notify();
    }

    fn on_global_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.key == "escape" {
            if self.save_conflict_modal.is_some() {
                self.save_conflict_modal = None;
                cx.notify();
                return;
            }
            if self.edit_modal.is_some() {
                self.request_close_edit_modal(cx);
                return;
            }
            self.show_legal_modal = false;
            self.show_settings_menu = false;
            cx.notify();
            return;
        }
        let cmd = ks.modifiers.platform || ks.modifiers.control;
        if cmd && ks.key == "q" {
            cx.quit();
        } else if cmd && ks.key == "s" && self.doc.is_some() {
            self.save_current_xml(cx);
        } else if cmd && ks.key == "o" && !self.cfg.no_interactive {
            self.open_file_dialog(cx);
        }
    }

    // ==================== RENDER SECTIONS ====================

    fn render_sidebar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let period_text = match &self.doc {
            Some(d) if !d.header.period_start.is_empty() && !d.header.period_end.is_empty() => {
                format!("{} → {}", d.header.period_start, d.header.period_end)
            }
            Some(d) if !d.header.date_created.is_empty() => d.header.date_created.clone(),
            Some(_) => "SAF-T D406".into(),
            None => "Niciun fișier încărcat".into(),
        };
        let mode_text = if self.cfg.no_interactive {
            "🔒 Mod integrat (fișier blocat)"
        } else {
            "Mod interactiv"
        };
        let file_name = self
            .doc
            .as_ref()
            .map(|d| d.file_name.clone())
            .unwrap_or_else(|| "Niciun fișier".into());

        let mut tree_col = div().flex().flex_col().gap_1().p_2();
        for br in NAV_TREE {
            let br_id = br.id.to_string();
            let expanded = self.expanded_branches.contains(br.id);
            let arrow = if expanded { "▾" } else { "▸" };
            let br_id_click = br_id.clone();

            tree_col = tree_col.child(
                div()
                    .id(SharedString::from(format!("br-{br_id}")))
                    .px_2()
                    .py_1()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_2))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.text_muted)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if this.expanded_branches.contains(&br_id_click) {
                                this.expanded_branches.remove(&br_id_click);
                            } else {
                                this.expanded_branches.insert(br_id_click.clone());
                            }
                            cx.notify();
                        }),
                    )
                    .child(arrow)
                    .child(br.label),
            );

            if expanded {
                for &(leaf_id, leaf_label) in br.leaves {
                    let active = self.view == leaf_id;
                    let cnt = self.nav_count(leaf_id);
                    let disabled = self.doc.is_none() && leaf_id != "nomenclatures";
                    let lid = leaf_id.to_string();

                    let mut row = div()
                        .id(SharedString::from(format!("nav-{leaf_id}")))
                        .pl_5()
                        .pr_2()
                        .py_1()
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_sm()
                        .bg(if active {
                            p.primary_soft
                        } else {
                            gpui::transparent_black()
                        })
                        .text_color(if active {
                            p.primary
                        } else if disabled {
                            p.text_muted
                        } else {
                            p.text
                        });
                    if !disabled {
                        row = row
                            .cursor_pointer()
                            .hover(|s| s.bg(p.surface_2))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.set_view(&lid, cx);
                                }),
                            );
                    }
                    row = row.child(leaf_label);
                    if cnt > 0 {
                        let badge_bg = if active {
                            p.primary
                        } else if leaf_id == "dashboard" || leaf_id == "changelog" {
                            p.warn_soft
                        } else {
                            p.surface_2
                        };
                        let badge_fg = if active {
                            p.white
                        } else if leaf_id == "dashboard" || leaf_id == "changelog" {
                            p.warn
                        } else {
                            p.text_muted
                        };
                        row = row.child(
                            div()
                                .px_2()
                                .rounded(px(999.0))
                                .bg(badge_bg)
                                .text_color(badge_fg)
                                .text_xs()
                                .child(cnt.to_string()),
                        );
                    }
                    tree_col = tree_col.child(row);
                }
            }
        }

        let mut footer = div()
            .p_3()
            .border_t_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .rounded(px(6.0))
                    .bg(p.surface_2)
                    .text_xs()
                    .text_color(p.text_muted)
                    .overflow_hidden()
                    .child(file_name),
            );
        if !self.cfg.no_interactive {
            footer = footer.child(
                div()
                    .id("btn-open-xml")
                    .px_3()
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.surface)
                    .hover(|s| s.bg(p.surface_2))
                    .cursor_pointer()
                    .text_center()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.open_file_dialog(cx)),
                    )
                    .child("📂 Încarcă alt XML..."),
            );
        }

        div()
            .w(px(270.0))
            .h_full()
            .flex_shrink_0()
            .bg(p.surface)
            .border_r_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .child(
                div()
                    .p_3()
                    .border_b_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                img(APP_ICON_64_PATH)
                                    .w(px(36.0))
                                    .h(px(36.0))
                                    .rounded(px(8.0)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("SAF-T Viewer"),
                                    )
                                    .child(
                                        div().text_xs().text_color(p.text_muted).child(period_text),
                                    ),
                            ),
                    )
                    .child(div().text_xs().text_color(p.text_muted).child(mode_text))
                    .child(
                        div()
                            .id("xml-support-tag")
                            .mt_1()
                            .px_2()
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .bg(p.primary_soft)
                            .text_color(p.primary)
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.set_view("nomenclatures", cx)),
                            )
                            .child(format!(
                                "🏷️ XML SAF-T: {XML_SUPPORT_DATE} (v{XML_SCHEMA_VERSION})"
                            )),
                    ),
            )
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(tree_col),
            )
            .child(footer)
    }

    fn render_topbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let company = self
            .doc
            .as_ref()
            .map(|d| format!("{} (CUI: {})", d.header.company.name, d.header.company.cui))
            .unwrap_or_default();
        let edit_count = self.doc.as_ref().map(|d| d.changelog.len()).unwrap_or(0);

        let mut right = div().flex().items_center().gap_2();
        if self.doc.is_some() {
            if edit_count > 0 {
                right = right.child(
                    div()
                        .id("btn-edits-pill")
                        .px_2()
                        .py_1()
                        .rounded(px(999.0))
                        .bg(p.warn_soft)
                        .text_color(p.warn)
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.set_view("changelog", cx)),
                        )
                        .child(format!("📝 {edit_count}")),
                );
            }
            right = right.child(
                div()
                    .id("btn-save-xml")
                    .px_3()
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(p.success)
                    .text_color(p.white)
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_current_xml(cx)),
                    )
                    .child(if self.is_dirty() {
                        "💾 Salvează *"
                    } else {
                        "💾 Salvează"
                    }),
            );
        }

        // Compact 3-line settings/actions menu button
        let bar = || div().w(px(15.0)).h(px(2.0)).rounded(px(1.0)).bg(p.text);
        right = right.child(
            div()
                .id("btn-settings-menu")
                .w(px(34.0))
                .h(px(32.0))
                .rounded(px(7.0))
                .border_1()
                .border_color(if self.show_settings_menu {
                    p.primary
                } else {
                    p.border_strong
                })
                .bg(if self.show_settings_menu {
                    p.primary_soft
                } else {
                    p.surface
                })
                .hover(|s| s.bg(p.surface_2))
                .cursor_pointer()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(3.5))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.show_settings_menu = !this.show_settings_menu;
                        cx.notify();
                    }),
                )
                .child(bar())
                .child(bar())
                .child(bar()),
        );

        div()
            .h(px(52.0))
            .px_4()
            .bg(p.surface)
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(view_title(&self.view)),
                    )
                    .when(!company.is_empty(), |el| {
                        el.child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded(px(999.0))
                                .bg(p.surface_2)
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(company),
                        )
                    }),
            )
            .child(right)
    }

    fn render_empty_state(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .w(px(620.0))
                    .p_8()
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_2()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .child(img(APP_ICON_128_PATH).w(px(64.0)).h(px(64.0)).rounded(px(14.0)))
                    .child(div().text_xl().font_weight(gpui::FontWeight::BOLD).child("Încarcă un fișier SAF-T D406 (.xml)"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.text_muted)
                            .text_center()
                            .child("Selectează un fișier XML D406 pentru analiză locală, validare față de nomenclatoarele ANAF (16.02.2026) și editare punctuală."),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(
                                div()
                                    .id("empty-open-btn")
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(p.primary)
                                    .text_color(p.white)
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.open_file_dialog(cx)))
                                    .child("📂 Selectează fișier XML"),
                            )
                            .child(
                                div()
                                    .id("empty-nom-btn")
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .bg(p.surface_2)
                                    .text_sm()
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.set_view("nomenclatures", cx)))
                                    .child(format!("📚 Nomenclatoare ANAF ({XML_SUPPORT_DATE})")),
                            ),
                    )
                    .child(
                        div()
                            .mt_2()
                            .p_3()
                            .rounded(px(8.0))
                            .bg(p.warn_soft)
                            .border_1()
                            .border_color(p.warn)
                            .text_xs()
                            .text_color(p.text)
                            .child(EDIT_DISCLAIMER),
                    ),
            )
            .into_any_element()
    }

    fn render_dashboard(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let d = self.doc.as_ref().unwrap();
        let cur = if d.header.currency.is_empty() {
            "RON"
        } else {
            &d.header.currency
        };
        let gl = &d.general_ledger;
        let sales = &d.source_documents.sales_invoices;
        let purch = &d.source_documents.purchase_invoices;
        let pay = &d.source_documents.payments;
        let gl_diff = gl.declared_debit - gl.declared_credit;

        let kpi = |label: String, value: String, meta: String, val_color: gpui::Hsla| {
            div()
                .flex_1()
                .p_4()
                .rounded(px(10.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(val_color)
                        .child(value),
                )
                .child(div().text_xs().text_color(p.text_muted).child(meta))
        };

        let mut audit_list = div().flex().flex_col().gap_2();
        for (i, chk) in d.audit.checks.iter().enumerate() {
            let (icon, accent) = match chk.status {
                AuditStatus::Ok => ("✅", p.success),
                AuditStatus::Warn => ("⚠️", p.warn),
                AuditStatus::Error => ("❌", p.danger),
            };
            let mut item = div()
                .p_3()
                .rounded(px(8.0))
                .bg(p.surface_2)
                .border_1()
                .border_color(p.border)
                .border_l_4()
                .border_color(accent)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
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
                                .child(format!("{icon} {}", chk.title)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(chk.desc.clone()),
                        ),
                );
            if let (Some(btn_txt), Some(act_view)) = (&chk.action_text, &chk.action_view) {
                let v = act_view.clone();
                let fk = chk.filter_key.clone();
                let fv = chk.filter_val.clone();
                item = item.child(
                    div()
                        .id(SharedString::from(format!("audit-act-{i}")))
                        .px_3()
                        .py_1()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(p.border_strong)
                        .bg(p.surface)
                        .hover(|s| s.bg(p.primary_soft))
                        .text_xs()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if fk.as_deref() == Some("unbalanced") {
                                    this.unbalanced_only = true;
                                }
                                this.set_view(&v, cx);
                                if let Some(val) = &fv {
                                    if fk.as_deref() == Some("account")
                                        || fk.as_deref() == Some("q")
                                    {
                                        this.search_query = val.clone();
                                        let val_c = val.clone();
                                        this.search_input
                                            .update(cx, |inp, cx| inp.set_value(val_c, cx));
                                    }
                                }
                                cx.notify();
                            }),
                        )
                        .child(btn_txt.clone()),
                );
            }
            audit_list = audit_list.child(item);
        }

        // Top 8 Customers & Suppliers
        let top_map = |invs: &[crate::saft::Invoice]| -> Vec<(String, f64)> {
            let mut m: HashMap<String, f64> = HashMap::new();
            for inv in invs {
                *m.entry(inv.partner_name.clone()).or_insert(0.0) += inv.gross;
            }
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            v.truncate(8);
            v
        };
        let render_top = |title: &str, items: Vec<(String, f64)>| {
            let mut list = div().flex().flex_col().gap_2();
            if items.is_empty() {
                list = list.child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Nu există date."),
                );
            } else {
                for (idx, (name, val)) in items.into_iter().enumerate() {
                    list = list.child(
                        div()
                            .flex()
                            .justify_between()
                            .text_xs()
                            .child(format!("{}. {name}", idx + 1))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(format!("{val:.2} {cur}")),
                            ),
                    );
                }
            }
            div()
                .flex_1()
                .p_4()
                .rounded(px(10.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(title.to_string()),
                )
                .child(list)
        };

        div()
            .id("dash-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .p_3()
                            .rounded(px(10.0))
                            .bg(p.warn_soft)
                            .border_1()
                            .border_color(p.warn)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(p.warn)
                                    .child(format!("Atenție — Suport schemă XML SAF-T ANAF: {XML_SUPPORT_DATE} (v{XML_SCHEMA_VERSION})")),
                            )
                            .child(div().text_xs().text_color(p.text).child(EDIT_DISCLAIMER)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(kpi(
                                "REGISTRU JURNAL — DEBIT".into(),
                                format!("{:.2} {cur}", gl.declared_debit),
                                format!("Credit: {:.2} | {}", gl.declared_credit, if gl_diff.abs() < 0.01 { "Echilibrat ✓".into() } else { format!("Dif: {gl_diff:.2}") }),
                                p.text,
                            ))
                            .child(kpi(
                                format!("FACTURI VÂNZARE ({})", sales.invoices.len()),
                                format!("{:.2} {cur}", sales.total_gross),
                                format!("Net: {:.2} | TVA: {:.2}", sales.total_net, sales.total_tax),
                                p.success,
                            ))
                            .child(kpi(
                                format!("FACTURI ACHIZIȚIE ({})", purch.invoices.len()),
                                format!("{:.2} {cur}", purch.total_gross),
                                format!("Net: {:.2} | TVA: {:.2}", purch.total_net, purch.total_tax),
                                p.warn,
                            ))
                            .child(kpi(
                                format!("PLĂȚI & ÎNCASĂRI ({})", pay.payments.len()),
                                format!("{:.2} {cur}", pay.total_debit.max(pay.total_credit)),
                                format!("Debit: {:.2} | Credit: {:.2}", pay.total_debit, pay.total_credit),
                                p.text,
                            )),
                    )
                    .child(
                        div()
                            .p_4()
                            .rounded(px(10.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).child("Verificări Automate de Consistență & Nomenclatoare ANAF"))
                                    .child(
                                        div()
                                            .id("btn-sync-gl")
                                            .px_3()
                                            .py_1()
                                            .rounded(px(6.0))
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .bg(p.surface_2)
                                            .hover(|s| s.bg(p.primary_soft))
                                            .text_xs()
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                                if let Some(doc) = &mut this.doc {
                                                    let (od, oc, nd, nc) = doc.sync_gl_totals(Store::global());
                                                    doc.record_change(
                                                        "Registru Jurnal",
                                                        "Totaluri Declarate GL",
                                                        "TotalDebit / TotalCredit",
                                                        format!("{od:.2} / {oc:.2}"),
                                                        format!("{nd:.2} / {nc:.2}"),
                                                        UndoAction::SyncGlTotals { old_debit: od, old_credit: oc },
                                                    );
                                                }
                                                this.set_toast("Totalurile GeneralLedgerEntries au fost sincronizate în XML.", false, cx);
                                            }))
                                            .child("🔄 Recalculează totaluri GL în XML"),
                                    ),
                            )
                            .child(audit_list),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(render_top("Top 8 Clienți (Brut)", top_map(&sales.invoices)))
                            .child(render_top("Top 8 Furnizori (Brut)", top_map(&purch.invoices))),
                    ),
            )
            .into_any_element()
    }

    fn render_header_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let d = self.doc.as_ref().unwrap();
        let h = &d.header;
        let c = &h.company;
        let noms = Store::global();

        let kv = |label: &str, val: &str| {
            div()
                .p_3()
                .rounded(px(8.0))
                .bg(p.surface_2)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(if val.is_empty() {
                            "—".to_string()
                        } else {
                            val.to_string()
                        }),
                )
        };

        let hc_info = noms
            .lookup_header_comment(&h.header_comment)
            .map(|x| format!("{} — {}", x.code, x.desc_ro))
            .unwrap_or_else(|| h.header_comment.clone());
        let tb_info = noms
            .lookup_tax_basis(&h.tax_accounting_basis)
            .map(|x| format!("{} — {}", x.code, x.desc_ro))
            .unwrap_or_else(|| h.tax_accounting_basis.clone());

        div()
            .id("header-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div().flex().justify_end().child(
                            div()
                                .id("btn-edit-header")
                                .px_4()
                                .py_2()
                                .rounded(px(8.0))
                                .bg(p.primary)
                                .text_color(p.white)
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_edit_modal(EditTarget::Header, cx)
                                    }),
                                )
                                .child("✏️ Editează Antet Declarație"),
                        ),
                    )
                    .child(
                        div()
                            .p_4()
                            .rounded(px(10.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Informații Companie"),
                            )
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(3)
                                    .gap_3()
                                    .child(kv("Denumire", &c.name))
                                    .child(kv("CUI / RegNo", &c.cui))
                                    .child(kv("IBAN Principal", &c.iban))
                                    .child(kv(
                                        "Stradă & Nr.",
                                        &format!("{} {}", c.street, c.street_no),
                                    ))
                                    .child(kv(
                                        "Oraș / Regiune",
                                        &format!("{} {}", c.city, c.region),
                                    ))
                                    .child(kv("Țară", &c.country))
                                    .child(kv(
                                        "Persoană Contact",
                                        &format!("{} {}", c.first_name, c.last_name),
                                    ))
                                    .child(kv("Telefon", &c.telephone))
                                    .child(kv("Email", &c.email)),
                            ),
                    )
                    .child(
                        div()
                            .p_4()
                            .rounded(px(10.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Metadate SAF-T D406"),
                            )
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(3)
                                    .gap_3()
                                    .child(kv(
                                        "Perioadă",
                                        &format!("{} → {}", h.period_start, h.period_end),
                                    ))
                                    .child(kv("Data Generării", &h.date_created))
                                    .child(kv("Monedă Implicită", &h.currency))
                                    .child(kv("HeaderComment (Tip)", &hc_info))
                                    .child(kv("TaxAccountingBasis", &tb_info))
                                    .child(kv("TaxEntity", &h.tax_entity))
                                    .child(kv("Versiune SAF-T", &h.version))
                                    .child(kv(
                                        "Țară / Regiune Audit",
                                        &format!("{} / {}", h.country, h.region),
                                    ))
                                    .child(kv(
                                        "Software",
                                        &format!(
                                            "{} {} {}",
                                            h.software_company, h.software_id, h.software_version
                                        ),
                                    )),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_table_view(
        &self,
        p: Palette,
        list_id: &'static str,
        headers: Vec<(&'static str, f32)>,
        totals: String,
        rows: Vec<(Vec<String>, Option<EditTarget>)>,
        csv_name: Option<&'static str>,
        extra_toolbar: Option<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let count = rows.len();
        let headers_for_csv: Vec<&'static str> = headers.iter().map(|(h, _)| *h).collect();
        let rows_for_csv: Vec<Vec<String>> = rows.iter().map(|(r, _)| r.clone()).collect();
        let widths: Vec<f32> = headers.iter().map(|(_, w)| *w).collect();

        let mut hdr_row = div()
            .h(px(34.0))
            .px_3()
            .bg(p.surface_2)
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap_2();
        for (h, w) in &headers {
            hdr_row = hdr_row.child(
                div()
                    .w(px(*w))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(p.text_muted)
                    .child(*h),
            );
        }

        let mut toolbar = div()
            .p_3()
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(self.search_input.clone()));
        if let Some(ex) = extra_toolbar {
            toolbar = toolbar.child(ex);
        }
        if let Some(cname) = csv_name {
            toolbar = toolbar.child(
                div()
                    .id(SharedString::from(format!("csv-{list_id}")))
                    .px_3()
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.surface)
                    .hover(|s| s.bg(p.surface_2))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.export_csv(cname, &headers_for_csv, rows_for_csv.clone(), cx);
                        }),
                    )
                    .child("⬇ Export CSV"),
            );
        }

        let list = uniform_list(
            list_id,
            count,
            cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|ix| {
                        let (cells, target) = &rows[ix];
                        let target_click = target.clone();
                        let mut r = div()
                            .id(SharedString::from(format!("{list_id}-r-{ix}")))
                            .h(px(32.0))
                            .px_3()
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .hover(|s| s.bg(p.surface_2));
                        if let Some(tgt) = target_click {
                            r = r.cursor_pointer().on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.open_edit_modal(tgt.clone(), cx);
                                }),
                            );
                        }
                        for (ci, val) in cells.iter().enumerate() {
                            let w = widths.get(ci).copied().unwrap_or(120.0);
                            r = r.child(
                                div()
                                    .w(px(w))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(val.clone()),
                            );
                        }
                        r
                    })
                    .collect()
            }),
        )
        .flex_1()
        .size_full();

        div()
            .size_full()
            .p_4()
            .child(
                div()
                    .size_full()
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(toolbar)
                    .when(!totals.is_empty(), |el| {
                        el.child(
                            div()
                                .px_3()
                                .py(px(6.0))
                                .bg(p.surface_2)
                                .border_b_1()
                                .border_color(p.border)
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(totals),
                        )
                    })
                    .child(hdr_row)
                    .child(list),
            )
            .into_any_element()
    }

    fn render_content(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.view == "nomenclatures" {
            return self.render_nomenclatures_view(p, cx);
        }
        if self.doc.is_none() {
            return self.render_empty_state(p, cx);
        }
        let d = self.doc.as_ref().unwrap();
        let noms = Store::global();
        let q = self.search_query.trim().to_lowercase();

        match self.view.as_str() {
            "dashboard" => self.render_dashboard(p, cx),
            "header" => self.render_header_view(p, cx),
            "changelog" => {
                let rows: Vec<_> = d
                    .changelog
                    .iter()
                    .filter(|c| {
                        q.is_empty()
                            || c.section.to_lowercase().contains(&q)
                            || c.target.to_lowercase().contains(&q)
                            || c.field.to_lowercase().contains(&q)
                            || c.old_value.to_lowercase().contains(&q)
                            || c.new_value.to_lowercase().contains(&q)
                    })
                    .map(|c| {
                        (
                            vec![
                                c.time.clone(),
                                c.section.clone(),
                                c.target.clone(),
                                c.field.clone(),
                                c.old_value.clone(),
                                c.new_value.clone(),
                            ],
                            None,
                        )
                    })
                    .collect();
                let undo_btn = div()
                    .id("btn-undo-all")
                    .px_3()
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.surface)
                    .hover(|s| s.bg(p.danger_soft))
                    .text_xs()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(doc) = &mut this.doc {
                                doc.undo_all(Store::global());
                            }
                            this.set_toast("Toate modificările au fost anulate.", false, cx);
                        }),
                    )
                    .child("↩ Anulează tot")
                    .into_any_element();
                self.render_table_view(
                    p,
                    "tbl-changelog",
                    vec![
                        ("Ora", 80.0),
                        ("Secțiune", 140.0),
                        ("Element", 200.0),
                        ("Câmp", 130.0),
                        ("Valoare Veche", 190.0),
                        ("Valoare Nouă", 190.0),
                    ],
                    format!("Total modificări active: {}", d.changelog.len()),
                    rows,
                    Some("changelog_saft.csv"),
                    Some(undo_btn),
                    cx,
                )
            }
            "accounts" => {
                let (mut od, mut oc, mut cd, mut cc) = (0.0, 0.0, 0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, a) in d.master_files.accounts.iter().enumerate() {
                    if !q.is_empty()
                        && !a.id.to_lowercase().contains(&q)
                        && !a.description.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    if self.non_zero_only && !a.has_non_zero {
                        continue;
                    }
                    od += a.open_debit;
                    oc += a.open_credit;
                    cd += a.close_debit;
                    cc += a.close_credit;
                    rows.push((
                        vec![
                            a.id.clone(),
                            a.description.clone(),
                            a.acc_type.clone(),
                            format!("{:.2}", a.open_debit),
                            format!("{:.2}", a.open_credit),
                            format!("{:.2}", a.close_debit),
                            format!("{:.2}", a.close_credit),
                            format!("{:.2}", a.variation),
                        ],
                        Some(EditTarget::Account(idx)),
                    ));
                }
                let nz_btn = self.render_toggle_chip(
                    p,
                    "nz-acc",
                    "Doar sold ≠ 0",
                    self.non_zero_only,
                    cx.listener(|this, _, _, cx| {
                        this.non_zero_only = !this.non_zero_only;
                        cx.notify();
                    }),
                );
                self.render_table_view(
                    p,
                    "tbl-accounts",
                    vec![("Cont", 90.0), ("Denumire", 280.0), ("Tip", 95.0), ("SI Debit", 105.0), ("SI Credit", 105.0), ("SF Debit", 105.0), ("SF Credit", 105.0), ("Variație", 100.0)],
                    format!("Conturi: {} | SI D: {od:.2} | SI C: {oc:.2} | SF D: {cd:.2} | SF C: {cc:.2} (click pe rând pt. editare)", rows.len()),
                    rows,
                    Some("plan_conturi.csv"),
                    Some(nz_btn),
                    cx,
                )
            }
            "customers" | "suppliers" => {
                let is_cust = self.view == "customers";
                let list = if is_cust {
                    &d.master_files.customers
                } else {
                    &d.master_files.suppliers
                };
                let (mut cd, mut cc) = (0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, pt) in list.iter().enumerate() {
                    if !q.is_empty()
                        && !pt.id.to_lowercase().contains(&q)
                        && !pt.name.to_lowercase().contains(&q)
                        && !pt.city.to_lowercase().contains(&q)
                        && !pt.account_id.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    if self.non_zero_only && !pt.has_non_zero {
                        continue;
                    }
                    cd += pt.close_debit;
                    cc += pt.close_credit;
                    rows.push((
                        vec![
                            pt.id.clone(),
                            pt.name.clone(),
                            pt.city.clone(),
                            pt.country.clone(),
                            pt.account_id.clone(),
                            format!("{:.2}", pt.open_debit),
                            format!("{:.2}", pt.open_credit),
                            format!("{:.2}", pt.close_debit),
                            format!("{:.2}", pt.close_credit),
                        ],
                        Some(EditTarget::Partner {
                            is_customer: is_cust,
                            idx,
                        }),
                    ));
                }
                let nz_btn = self.render_toggle_chip(
                    p,
                    "nz-part",
                    "Doar sold ≠ 0",
                    self.non_zero_only,
                    cx.listener(|this, _, _, cx| {
                        this.non_zero_only = !this.non_zero_only;
                        cx.notify();
                    }),
                );
                self.render_table_view(
                    p,
                    if is_cust { "tbl-cust" } else { "tbl-sup" },
                    vec![
                        ("ID / CUI", 120.0),
                        ("Denumire", 240.0),
                        ("Oraș", 110.0),
                        ("Țară", 50.0),
                        ("Cont", 80.0),
                        ("SI D", 95.0),
                        ("SI C", 95.0),
                        ("SF D", 95.0),
                        ("SF C", 95.0),
                    ],
                    format!(
                        "Total: {} | Sold Final D: {cd:.2} | Sold Final C: {cc:.2}",
                        rows.len()
                    ),
                    rows,
                    Some(if is_cust {
                        "clienti.csv"
                    } else {
                        "furnizori.csv"
                    }),
                    Some(nz_btn),
                    cx,
                )
            }
            "products" => {
                let mut rows = Vec::new();
                for (idx, pr) in d.master_files.products.iter().enumerate() {
                    if !q.is_empty()
                        && !pr.code.to_lowercase().contains(&q)
                        && !pr.description.to_lowercase().contains(&q)
                        && !pr.commodity_code.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let nc_desc = noms
                        .lookup_nc8(&pr.commodity_code)
                        .map(|n| n.desc_ro.clone())
                        .unwrap_or_default();
                    rows.push((
                        vec![
                            pr.code.clone(),
                            pr.description.clone(),
                            pr.commodity_code.clone(),
                            nc_desc,
                            pr.uom_base.clone(),
                            pr.uom_standard.clone(),
                        ],
                        Some(EditTarget::Product(idx)),
                    ));
                }
                self.render_table_view(
                    p,
                    "tbl-products",
                    vec![
                        ("Cod Produs", 120.0),
                        ("Descriere", 240.0),
                        ("Cod NC8", 95.0),
                        ("Descriere NC8 (ANAF)", 260.0),
                        ("UM Bază", 75.0),
                        ("UM Std", 75.0),
                    ],
                    format!("Produse: {}", rows.len()),
                    rows,
                    Some("produse.csv"),
                    None,
                    cx,
                )
            }
            "taxes" => {
                let tab_btn = self.render_toggle_chip(
                    p,
                    "tab-uom",
                    if self.tax_tab_uom {
                        "Afișează: Unități de Măsură"
                    } else {
                        "Afișează: Tabela de Taxe"
                    },
                    self.tax_tab_uom,
                    cx.listener(|this, _, _, cx| {
                        this.tax_tab_uom = !this.tax_tab_uom;
                        cx.notify();
                    }),
                );
                if !self.tax_tab_uom {
                    let rows: Vec<_> = d
                        .master_files
                        .taxes
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| {
                            q.is_empty()
                                || t.tax_code.to_lowercase().contains(&q)
                                || t.description.to_lowercase().contains(&q)
                        })
                        .map(|(idx, t)| {
                            let anaf = match noms.lookup_tax_code(&t.tax_code) {
                                Some((desc, true)) => format!("[INACTIV] {desc}"),
                                Some((desc, false)) => desc,
                                None => "⚠ Necunoscut în ANAF".into(),
                            };
                            (
                                vec![
                                    t.tax_type.clone(),
                                    t.tax_code.clone(),
                                    t.description.clone(),
                                    anaf,
                                    format!("{:.2}%", t.percentage),
                                    t.country.clone(),
                                ],
                                Some(EditTarget::Tax(idx)),
                            )
                        })
                        .collect();
                    self.render_table_view(
                        p,
                        "tbl-taxes",
                        vec![
                            ("Tip", 75.0),
                            ("Cod Taxă", 90.0),
                            ("Descriere XML", 210.0),
                            ("Descriere ANAF (2026)", 310.0),
                            ("Cotă", 75.0),
                            ("Țară", 55.0),
                        ],
                        format!(
                            "Taxe: {} (click pe butonul din dreapta pt. Unități de Măsură)",
                            rows.len()
                        ),
                        rows,
                        Some("taxe.csv"),
                        Some(tab_btn),
                        cx,
                    )
                } else {
                    let rows: Vec<_> = d
                        .master_files
                        .uoms
                        .iter()
                        .enumerate()
                        .filter(|(_, u)| {
                            q.is_empty()
                                || u.code.to_lowercase().contains(&q)
                                || u.description.to_lowercase().contains(&q)
                        })
                        .map(|(idx, u)| {
                            let anaf = noms
                                .lookup_uom(&u.code)
                                .map(|x| x.desc_ro.clone())
                                .unwrap_or_else(|| "⚠ Necunoscut în ANAF".into());
                            (
                                vec![u.code.clone(), u.description.clone(), anaf],
                                Some(EditTarget::Uom(idx)),
                            )
                        })
                        .collect();
                    self.render_table_view(
                        p,
                        "tbl-uoms",
                        vec![
                            ("Cod UM", 120.0),
                            ("Descriere XML", 280.0),
                            ("Descriere ANAF (Unitati_masura)", 400.0),
                        ],
                        format!("Unități de măsură: {}", rows.len()),
                        rows,
                        Some("uom.csv"),
                        Some(tab_btn),
                        cx,
                    )
                }
            }
            "taxonomies" => {
                let rows = d
                    .master_files
                    .taxonomies
                    .iter()
                    .map(|t| {
                        (
                            vec![
                                t.reference.clone(),
                                t.code.clone(),
                                t.cluster_id.clone(),
                                t.cluster_ctx.clone(),
                                t.account_id.clone(),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-taxonomies",
                    vec![
                        ("Referință", 220.0),
                        ("Cod", 160.0),
                        ("Cluster ID", 140.0),
                        ("Context", 140.0),
                        ("AccountID", 110.0),
                    ],
                    format!("Taxonomii: {}", d.master_files.taxonomies.len()),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            "analysis_moves" => {
                let tab_btn = self.render_toggle_chip(
                    p,
                    "tab-am",
                    if self.analysis_tab_moves {
                        "Afișează: Tipuri Mișcări"
                    } else {
                        "Afișează: Tipuri Analiză"
                    },
                    self.analysis_tab_moves,
                    cx.listener(|this, _, _, cx| {
                        this.analysis_tab_moves = !this.analysis_tab_moves;
                        cx.notify();
                    }),
                );
                if !self.analysis_tab_moves {
                    let rows = d
                        .master_files
                        .analysis_types
                        .iter()
                        .map(|x| {
                            (
                                vec![
                                    x.analysis_type.clone(),
                                    x.type_description.clone(),
                                    x.analysis_id.clone(),
                                    x.id_description.clone(),
                                ],
                                None,
                            )
                        })
                        .collect();
                    self.render_table_view(
                        p,
                        "tbl-analysis",
                        vec![
                            ("AnalysisType", 120.0),
                            ("Descriere Tip", 260.0),
                            ("AnalysisID", 120.0),
                            ("Descriere ID", 280.0),
                        ],
                        format!("Tipuri Analiză: {}", d.master_files.analysis_types.len()),
                        rows,
                        None,
                        Some(tab_btn),
                        cx,
                    )
                } else {
                    let rows = d
                        .master_files
                        .movement_types
                        .iter()
                        .map(|x| {
                            let anaf = noms
                                .lookup_stock_movement(&x.movement_type)
                                .map(|m| m.desc_ro.clone())
                                .unwrap_or_default();
                            (
                                vec![x.movement_type.clone(), x.description.clone(), anaf],
                                None,
                            )
                        })
                        .collect();
                    self.render_table_view(
                        p,
                        "tbl-movtypes",
                        vec![
                            ("MovementType", 120.0),
                            ("Descriere XML", 280.0),
                            ("Descriere ANAF", 340.0),
                        ],
                        format!("Tipuri Mișcări: {}", d.master_files.movement_types.len()),
                        rows,
                        None,
                        Some(tab_btn),
                        cx,
                    )
                }
            }
            "physical_stock" => {
                let rows = d
                    .master_files
                    .physical_stock
                    .iter()
                    .map(|x| {
                        (
                            vec![
                                x.warehouse_id.clone(),
                                x.product_code.clone(),
                                x.stock_account_no.clone(),
                                x.uom.clone(),
                                format!("{:.2}", x.unit_price),
                                format!("{:.4}", x.open_qty),
                                format!("{:.2}", x.open_value),
                                format!("{:.4}", x.close_qty),
                                format!("{:.2}", x.close_value),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-pstock",
                    vec![
                        ("Depozit", 100.0),
                        ("Produs", 130.0),
                        ("Cont", 95.0),
                        ("UM", 60.0),
                        ("Preț", 90.0),
                        ("Cant. Iniț.", 95.0),
                        ("Val. Iniț.", 100.0),
                        ("Cant. Fin.", 95.0),
                        ("Val. Fin.", 100.0),
                    ],
                    format!("Stocuri Fizice: {}", d.master_files.physical_stock.len()),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            "owners" => {
                let rows = d
                    .master_files
                    .owners
                    .iter()
                    .map(|o| {
                        (
                            vec![
                                o.owner_id.clone(),
                                o.reg_no.clone(),
                                o.name.clone(),
                                o.city.clone(),
                                o.country.clone(),
                                o.account_id.clone(),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-owners",
                    vec![
                        ("OwnerID", 130.0),
                        ("CUI / RegNo", 130.0),
                        ("Denumire", 260.0),
                        ("Oraș", 120.0),
                        ("Țară", 60.0),
                        ("AccountID", 100.0),
                    ],
                    format!("Proprietari: {}", d.master_files.owners.len()),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            "assets" => {
                let rows = d
                    .master_files
                    .assets
                    .iter()
                    .map(|a| {
                        (
                            vec![
                                a.asset_id.clone(),
                                a.account_id.clone(),
                                a.description.clone(),
                                a.acquisition_date.clone(),
                                format!("{:.2}", a.acq_cost_begin),
                                format!("{:.2}", a.acq_cost_end),
                                format!("{:.2}", a.depreciation_period),
                                format!("{:.2}", a.book_value_end),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-assets",
                    vec![
                        ("AssetID", 110.0),
                        ("Cont", 85.0),
                        ("Descriere", 240.0),
                        ("Dată Achiz.", 100.0),
                        ("Cost Iniț.", 100.0),
                        ("Cost Fin.", 100.0),
                        ("Amort. Per.", 100.0),
                        ("Val. Fin.", 100.0),
                    ],
                    format!("Active: {}", d.master_files.assets.len()),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            "gl-transactions" => {
                let (mut sd, mut sc) = (0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, tx) in d.general_ledger.transactions.iter().enumerate() {
                    if !q.is_empty()
                        && !tx.id.to_lowercase().contains(&q)
                        && !tx.description.to_lowercase().contains(&q)
                        && !tx.journal_id.to_lowercase().contains(&q)
                        && !tx.date.contains(&q)
                    {
                        continue;
                    }
                    if self.unbalanced_only && tx.is_balanced {
                        continue;
                    }
                    sd += tx.total_debit;
                    sc += tx.total_credit;
                    rows.push((
                        vec![
                            tx.date.clone(),
                            tx.journal_id.clone(),
                            tx.id.clone(),
                            tx.description.clone(),
                            tx.line_indices.len().to_string(),
                            format!("{:.2}", tx.total_debit),
                            format!("{:.2}", tx.total_credit),
                            if tx.is_balanced {
                                "OK".into()
                            } else {
                                format!("Dif: {:.2}", tx.diff)
                            },
                        ],
                        Some(EditTarget::Transaction(idx)),
                    ));
                }
                let unbal_btn = self.render_toggle_chip(
                    p,
                    "chk-unbal",
                    "Doar neechilibrate",
                    self.unbalanced_only,
                    cx.listener(|this, _, _, cx| {
                        this.unbalanced_only = !this.unbalanced_only;
                        cx.notify();
                    }),
                );
                self.render_table_view(
                    p,
                    "tbl-gl-tx",
                    vec![
                        ("Dată", 95.0),
                        ("Jurnal", 80.0),
                        ("ID Tranzacție", 140.0),
                        ("Descriere", 240.0),
                        ("Linii", 55.0),
                        ("Total Debit", 110.0),
                        ("Total Credit", 110.0),
                        ("Stare", 95.0),
                    ],
                    format!(
                        "Tranzacții: {} | Debit: {sd:.2} | Credit: {sc:.2} | Dif: {:.2}",
                        rows.len(),
                        sd - sc
                    ),
                    rows,
                    Some("registru_jurnal.csv"),
                    Some(unbal_btn),
                    cx,
                )
            }
            "gl-lines" => {
                let (mut sd, mut sc) = (0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, l) in d.general_ledger.lines.iter().enumerate() {
                    if !q.is_empty()
                        && !l.account_id.to_lowercase().contains(&q)
                        && !l.description.to_lowercase().contains(&q)
                        && !l.transaction_id.to_lowercase().contains(&q)
                        && !l.partner_name.to_lowercase().contains(&q)
                        && !l.tax_code.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    sd += l.debit;
                    sc += l.credit;
                    let acc_txt = if is_valid_account_id(d, &l.account_id) {
                        l.account_id.clone()
                    } else {
                        format!("⚠ {}", l.account_id)
                    };
                    rows.push((
                        vec![
                            l.transaction_date.clone(),
                            l.journal_id.clone(),
                            acc_txt,
                            if !l.partner_name.is_empty() {
                                l.partner_name.clone()
                            } else {
                                l.partner_id.clone()
                            },
                            l.description.clone(),
                            if l.debit != 0.0 {
                                format!("{:.2}", l.debit)
                            } else {
                                String::new()
                            },
                            if l.credit != 0.0 {
                                format!("{:.2}", l.credit)
                            } else {
                                String::new()
                            },
                            l.tax_code.clone(),
                        ],
                        Some(EditTarget::GlLine(idx)),
                    ));
                }
                self.render_table_view(
                    p,
                    "tbl-gl-lines",
                    vec![
                        ("Dată", 90.0),
                        ("Jurnal", 70.0),
                        ("Cont", 90.0),
                        ("Partener", 170.0),
                        ("Descriere", 250.0),
                        ("Debit", 100.0),
                        ("Credit", 100.0),
                        ("Cod Taxă", 85.0),
                    ],
                    format!(
                        "Linii: {} | Debit: {sd:.2} | Credit: {sc:.2} | Sold (D-C): {:.2}",
                        rows.len(),
                        sd - sc
                    ),
                    rows,
                    Some("linii_contabile.csv"),
                    None,
                    cx,
                )
            }
            "sales" | "purchases" => {
                let is_sales = self.view == "sales";
                let grp = if is_sales {
                    &d.source_documents.sales_invoices
                } else {
                    &d.source_documents.purchase_invoices
                };
                let (mut net, mut tax, mut gross) = (0.0, 0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, inv) in grp.invoices.iter().enumerate() {
                    if !q.is_empty()
                        && !inv.invoice_no.to_lowercase().contains(&q)
                        && !inv.partner_name.to_lowercase().contains(&q)
                        && !inv.partner_id.to_lowercase().contains(&q)
                        && !inv.date.contains(&q)
                    {
                        continue;
                    }
                    net += inv.net;
                    tax += inv.tax;
                    gross += inv.gross;
                    rows.push((
                        vec![
                            inv.invoice_no.clone(),
                            inv.date.clone(),
                            inv.partner_name.clone(),
                            inv.account_id.clone(),
                            inv.inv_type.clone(),
                            inv.lines.len().to_string(),
                            format!("{:.2}", inv.net),
                            format!("{:.2}", inv.tax),
                            format!("{:.2}", inv.gross),
                        ],
                        Some(EditTarget::Invoice { is_sales, idx }),
                    ));
                }
                self.render_table_view(
                    p,
                    if is_sales { "tbl-sales" } else { "tbl-purch" },
                    vec![
                        ("Nr. Factură", 130.0),
                        ("Dată", 90.0),
                        (if is_sales { "Client" } else { "Furnizor" }, 230.0),
                        ("Cont", 80.0),
                        ("Tip", 60.0),
                        ("Linii", 50.0),
                        ("Net", 100.0),
                        ("TVA", 95.0),
                        ("Brut", 105.0),
                    ],
                    format!(
                        "Facturi: {} | Net: {net:.2} | TVA: {tax:.2} | Brut: {gross:.2}",
                        rows.len()
                    ),
                    rows,
                    Some(if is_sales {
                        "facturi_vanzare.csv"
                    } else {
                        "facturi_achizitie.csv"
                    }),
                    None,
                    cx,
                )
            }
            "payments" => {
                let (mut sd, mut sc) = (0.0, 0.0);
                let mut rows = Vec::new();
                for (idx, pay) in d.source_documents.payments.payments.iter().enumerate() {
                    if !q.is_empty()
                        && !pay.ref_no.to_lowercase().contains(&q)
                        && !pay.partner_name.to_lowercase().contains(&q)
                        && !pay.description.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    sd += pay.debit;
                    sc += pay.credit;
                    rows.push((
                        vec![
                            pay.ref_no.clone(),
                            pay.date.clone(),
                            pay.method.clone(),
                            pay.partner_name.clone(),
                            pay.description.clone(),
                            if pay.debit != 0.0 {
                                format!("{:.2}", pay.debit)
                            } else {
                                String::new()
                            },
                            if pay.credit != 0.0 {
                                format!("{:.2}", pay.credit)
                            } else {
                                String::new()
                            },
                        ],
                        Some(EditTarget::Payment(idx)),
                    ));
                }
                self.render_table_view(
                    p,
                    "tbl-payments",
                    vec![
                        ("Referință", 130.0),
                        ("Dată", 90.0),
                        ("Metodă", 70.0),
                        ("Partener", 200.0),
                        ("Descriere", 240.0),
                        ("Debit", 100.0),
                        ("Credit", 100.0),
                    ],
                    format!("Plăți: {} | Debit: {sd:.2} | Credit: {sc:.2}", rows.len()),
                    rows,
                    Some("plati_incasari.csv"),
                    None,
                    cx,
                )
            }
            "stock-movements" => {
                let rows = d
                    .source_documents
                    .movement_of_goods
                    .movements
                    .iter()
                    .map(|m| {
                        let anaf = noms
                            .lookup_stock_movement(&m.movement_type)
                            .map(|x| x.desc_ro.clone())
                            .unwrap_or_default();
                        (
                            vec![
                                m.reference.clone(),
                                m.date.clone(),
                                m.movement_type.clone(),
                                anaf,
                                m.line_count.to_string(),
                                format!("{:.4}", m.total_qty),
                                format!("{:.2}", m.total_value),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-stockmov",
                    vec![
                        ("Referință", 130.0),
                        ("Dată", 95.0),
                        ("Tip", 80.0),
                        ("Descriere ANAF", 260.0),
                        ("Linii", 55.0),
                        ("Cant.", 100.0),
                        ("Valoare", 110.0),
                    ],
                    format!(
                        "Mișcări de Bunuri: {}",
                        d.source_documents.movement_of_goods.movements.len()
                    ),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            "asset-txs" => {
                let rows = d
                    .source_documents
                    .asset_transactions
                    .transactions
                    .iter()
                    .map(|t| {
                        let anaf = noms
                            .lookup_asset_movement(&t.tx_type)
                            .map(|x| x.desc_ro.clone())
                            .unwrap_or_default();
                        (
                            vec![
                                t.tx_id.clone(),
                                t.asset_id.clone(),
                                t.tx_date.clone(),
                                t.tx_type.clone(),
                                anaf,
                                t.description.clone(),
                                format!("{:.2}", t.tx_amount),
                            ],
                            None,
                        )
                    })
                    .collect();
                self.render_table_view(
                    p,
                    "tbl-assettx",
                    vec![
                        ("Tx ID", 120.0),
                        ("Asset ID", 100.0),
                        ("Dată", 90.0),
                        ("Tip", 75.0),
                        ("Descriere ANAF", 200.0),
                        ("Descriere", 200.0),
                        ("Valoare", 105.0),
                    ],
                    format!(
                        "Tranzacții Active: {}",
                        d.source_documents.asset_transactions.transactions.len()
                    ),
                    rows,
                    None,
                    None,
                    cx,
                )
            }
            _ => self.render_dashboard(p, cx),
        }
    }

    fn render_nomenclatures_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let noms = Store::global();
        let cats = noms.catalogs();
        let active_cat = cats.get(self.selected_catalog_idx);

        let mut cat_list = div().flex().flex_col().gap_1().p_2();
        for (i, c) in cats.iter().enumerate() {
            let active = i == self.selected_catalog_idx;
            cat_list = cat_list.child(
                div()
                    .id(SharedString::from(format!("cat-{i}")))
                    .px_2()
                    .py_1()
                    .rounded(px(6.0))
                    .bg(if active {
                        p.primary_soft
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if active { p.primary } else { p.text })
                    .hover(|s| s.bg(p.surface_2))
                    .cursor_pointer()
                    .text_xs()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.selected_catalog_idx = i;
                            this.refresh_nom_results();
                            cx.notify();
                        }),
                    )
                    .child(format!("{} ({})", c.title, c.count)),
            );
        }

        let results = self.nom_results.clone();
        let count = results.len();
        let list = uniform_list(
            "tbl-noms",
            count,
            cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|ix| {
                        let e = &results[ix];
                        let code_copy = e.code.clone();
                        div()
                            .id(SharedString::from(format!("nom-r-{ix}")))
                            .h(px(32.0))
                            .px_3()
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.surface_2))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        code_copy.clone(),
                                    ));
                                    this.set_toast(
                                        format!("Cod copiat în clipboard: {code_copy}"),
                                        false,
                                        cx,
                                    );
                                }),
                            )
                            .child(
                                div()
                                    .w(px(100.0))
                                    .flex_shrink_0()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(e.code.clone()),
                            )
                            .child(
                                div()
                                    .w(px(360.0))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(e.name_ro.clone()),
                            )
                            .child(
                                div()
                                    .w(px(220.0))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_color(p.text_muted)
                                    .child(e.extra.clone()),
                            )
                            .child(div().w(px(70.0)).flex_shrink_0().child(e.status.clone()))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .size_full();

        div()
            .size_full()
            .p_4()
            .flex()
            .gap_3()
            .child(
                div()
                    .id("nom-cats-scroll")
                    .w(px(280.0))
                    .h_full()
                    .flex_shrink_0()
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .overflow_y_scroll()
                    .child(cat_list),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .p_3()
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(self.search_input.clone())),
                    )
                    .child(
                        div()
                            .px_3()
                            .py(px(6.0))
                            .bg(p.surface_2)
                            .border_b_1()
                            .border_color(p.border)
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!(
                                "{} | Rezultate: {} (click pe rând pentru a copia codul)",
                                active_cat.map(|c| c.title.as_str()).unwrap_or(""),
                                count
                            )),
                    )
                    .child(
                        div()
                            .h(px(32.0))
                            .px_3()
                            .bg(p.surface_2)
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(p.text_muted)
                            .child(div().w(px(100.0)).child("Cod"))
                            .child(div().w(px(360.0)).child("Descriere (RO)"))
                            .child(div().w(px(220.0)).child("Detalii"))
                            .child(div().w(px(70.0)).child("Stare")),
                    )
                    .child(list),
            )
            .into_any_element()
    }

    fn render_toggle_chip(
        &self,
        p: Palette,
        id: &'static str,
        label: &'static str,
        active: bool,
        on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> gpui::AnyElement {
        div()
            .id(id)
            .px_3()
            .py(px(6.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(if active { p.primary } else { p.border_strong })
            .bg(if active { p.primary_soft } else { p.surface })
            .text_color(if active { p.primary } else { p.text })
            .text_xs()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, on_click)
            .child(label)
            .into_any_element()
    }

    fn render_edit_modal(
        &self,
        modal: &EditModal,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let mut fields_col = div().flex().flex_col().gap_3();
        for f in &modal.fields {
            fields_col = fields_col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.text_muted)
                            .child(f.label.clone()),
                    )
                    .child(f.input.clone())
                    .when(!f.hint.is_empty(), |el| {
                        el.child(div().text_xs().text_color(p.primary).child(f.hint.clone()))
                    }),
            );
        }

        if !modal.sub_items.is_empty() {
            let mut sub_box = div()
                .mt_3()
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text_muted)
                        .child(format!(
                            "Linii ({}) — click pentru editare:",
                            modal.sub_items.len()
                        )),
                );
            for (i, (label, sub_t)) in modal.sub_items.iter().enumerate() {
                let st = sub_t.clone();
                sub_box = sub_box.child(
                    div()
                        .id(SharedString::from(format!("sub-item-{i}")))
                        .px_2()
                        .py_1()
                        .rounded(px(6.0))
                        .bg(p.surface_2)
                        .hover(|s| s.bg(p.primary_soft))
                        .text_xs()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.open_edit_modal(st.clone(), cx);
                            }),
                        )
                        .child(label.clone()),
                );
            }
            fields_col = fields_col.child(sub_box);
        }

        // Backdrop blocks ALL background interactions (.occlude() + stop_propagation)
        // Clicking outside checks for unsaved edits and shows diff confirmation if any exist.
        let inner_card = if let Some(diffs) = &modal.pending_close_diffs {
            let mut diff_list = div().flex().flex_col().gap_2();
            for (label, old_v, new_v) in diffs {
                let old_disp = if old_v.is_empty() {
                    "(gol)".to_string()
                } else {
                    old_v.clone()
                };
                let new_disp = if new_v.is_empty() {
                    "(gol)".to_string()
                } else {
                    new_v.clone()
                };
                diff_list = diff_list.child(
                    div()
                        .p_2()
                        .rounded(px(7.0))
                        .bg(p.surface_2)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(p.danger_soft)
                                        .text_color(p.danger)
                                        .child(old_disp),
                                )
                                .child(div().text_color(p.text_muted).child("→"))
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(p.success_soft)
                                        .text_color(p.success)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .child(new_disp),
                                ),
                        ),
                );
            }

            div()
                .id("edit-confirm-card")
                .w(px(580.0))
                .max_h(px(620.0))
                .rounded(px(12.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.warn)
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .p_4()
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(format!("⚠️ Modificări nesalvate — {}", modal.title)),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(format!(
                            "Ai efectuat {} modificări. Ce dorești să faci cu ele?",
                            diffs.len()
                        ))),
                )
                .child(
                    div()
                        .id("diff-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_4()
                        .child(diff_list),
                )
                .child(
                    div()
                        .p_3()
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("diff-back")
                                .px_3()
                                .py(px(6.0))
                                .rounded(px(7.0))
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_2))
                                .text_xs()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(m) = &mut this.edit_modal {
                                            m.pending_close_diffs = None;
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child("← Înapoi la editare"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id("diff-discard")
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded(px(7.0))
                                        .bg(p.danger)
                                        .text_color(p.white)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.edit_modal = None;
                                                cx.notify();
                                            }),
                                        )
                                        .child("🗑️ Anulează modificările"),
                                )
                                .child(
                                    div()
                                        .id("diff-save")
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded(px(7.0))
                                        .bg(p.success)
                                        .text_color(p.white)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| this.apply_edit_modal(cx)),
                                        )
                                        .child("💾 Salvează modificările"),
                                ),
                        ),
                )
        } else {
            div()
                .id("edit-modal-card")
                .w(px(640.0))
                .max_h(px(680.0))
                .rounded(px(12.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .p_4()
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child(modal.title.clone()),
                                )
                                .when(!modal.subtitle.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(modal.subtitle.clone()),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id("modal-close-x")
                                .px_2()
                                .py_1()
                                .rounded(px(6.0))
                                .hover(|s| s.bg(p.surface_2))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.request_close_edit_modal(cx);
                                    }),
                                )
                                .child("✕"),
                        ),
                )
                .child(
                    div()
                        .id("modal-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_4()
                        .child(fields_col),
                )
                .child(
                    div()
                        .p_3()
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id("modal-cancel")
                                .px_4()
                                .py(px(6.0))
                                .rounded(px(7.0))
                                .border_1()
                                .border_color(p.border_strong)
                                .cursor_pointer()
                                .text_xs()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.request_close_edit_modal(cx);
                                    }),
                                )
                                .child("Închide"),
                        )
                        .when(self.edit_mode, |el| {
                            el.child(
                                div()
                                    .id("modal-save")
                                    .px_4()
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(p.primary)
                                    .text_color(p.white)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.apply_edit_modal(cx)),
                                    )
                                    .child("Salvează modificările"),
                            )
                        }),
                )
        };

        div()
            .id("edit-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.55))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.request_close_edit_modal(cx);
                }),
            )
            .child(inner_card)
            .into_any_element()
    }

    fn render_save_conflict_modal(
        &self,
        modal: &SaveConflictModal,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let target_name = modal
            .target_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| modal.target_path.display().to_string());
        let target_dir = modal
            .target_path
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| ".".to_string());
        let target_path_overwrite = modal.target_path.clone();
        let parent_dir = modal
            .target_path
            .parent()
            .map(|d| d.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let orig_path = modal.original_path.clone();
        let rename_input = modal.rename_input.clone();

        div()
            .id("save-conflict-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.55))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.save_conflict_modal = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("save-conflict-card")
                    .w(px(560.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.warn)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .p_4()
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_base().font_weight(gpui::FontWeight::BOLD).child("⚠️ Fișierul editat există deja"))
                            .child(div().text_xs().text_color(p.text_muted).child(format!("Director: {target_dir}"))),
                    )
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().text_sm().child(format!(
                                "Fișierul \"{target_name}\" există deja pe disc. Pentru a proteja fișierul original, poți suprascrie copia editată existentă sau poți alege un alt nume:"
                            )))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(p.text_muted).child("Redenumește manual (în același director):"))
                                    .child(rename_input.clone()),
                            ),
                    )
                    .child(
                        div()
                            .p_3()
                            .border_t_1()
                            .border_color(p.border)
                            .flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("conflict-cancel")
                                    .px_3()
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .hover(|s| s.bg(p.surface_2))
                                    .text_xs()
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                        this.save_conflict_modal = None;
                                        cx.notify();
                                    }))
                                    .child("Anulează"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("conflict-overwrite")
                                            .px_3()
                                            .py(px(6.0))
                                            .rounded(px(7.0))
                                            .bg(p.warn)
                                            .text_color(p.white)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                                this.write_doc_to_path(&target_path_overwrite, cx);
                                            }))
                                            .child("Suprascrie existent"),
                                    )
                                    .child(
                                        div()
                                            .id("conflict-rename-save")
                                            .px_3()
                                            .py(px(6.0))
                                            .rounded(px(7.0))
                                            .bg(p.success)
                                            .text_color(p.white)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                                let mut name = rename_input.read(cx).value.trim().to_string();
                                                if name.is_empty() {
                                                    this.set_toast("Introdu un nume valid de fișier.", true, cx);
                                                    return;
                                                }
                                                if !name.to_lowercase().ends_with(".xml") {
                                                    name.push_str(".xml");
                                                }
                                                let new_path = parent_dir.join(&name);
                                                if orig_path.as_ref() == Some(&new_path) {
                                                    this.set_toast("Nu poți suprascrie fișierul original! Alege alt nume.", true, cx);
                                                    return;
                                                }
                                                this.write_doc_to_path(&new_path, cx);
                                            }))
                                            .child("💾 Salvează cu noul nume"),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_settings_menu(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let has_doc = self.doc.is_some();
        let edit_count = self.doc.as_ref().map(|d| d.changelog.len()).unwrap_or(0);

        let menu_item =
            |id: &'static str,
             label: String,
             shortcut: &'static str,
             on_click: Box<dyn Fn(&gpui::MouseDownEvent, &mut Window, &mut App)>| {
                div()
                    .id(id)
                    .px_3()
                    .py(px(7.0))
                    .rounded(px(6.0))
                    .hover(|s| s.bg(p.surface_2))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_xs()
                    .text_color(p.text)
                    .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                        on_click(ev, window, cx);
                    })
                    .child(label)
                    .when(!shortcut.is_empty(), |el| {
                        el.child(div().text_color(p.text_muted).child(shortcut))
                    })
            };

        let sep = || div().my_1().h(px(1.0)).w_full().bg(p.border);

        let mut panel = div()
            .w(px(260.0))
            .p_2()
            .rounded(px(10.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.0));

        // File actions
        if !self.cfg.no_interactive {
            panel = panel.child(menu_item(
                "m-open",
                "📂 Încarcă alt XML...".into(),
                "⌘O",
                Box::new(cx.listener(|this, _, _, cx| {
                    this.show_settings_menu = false;
                    this.open_file_dialog(cx);
                })),
            ));
        }
        if has_doc {
            panel = panel.child(menu_item(
                "m-save",
                if self.is_dirty() {
                    "💾 Salvează XML *".into()
                } else {
                    "💾 Salvează XML".into()
                },
                "⌘S",
                Box::new(cx.listener(|this, _, _, cx| {
                    this.show_settings_menu = false;
                    this.save_current_xml(cx);
                })),
            ));
            if !self.cfg.no_interactive {
                panel = panel.child(menu_item(
                    "m-save-as",
                    "📄 Salvează ca...".into(),
                    "",
                    Box::new(cx.listener(|this, _, _, cx| {
                        this.show_settings_menu = false;
                        this.save_as_dialog(cx);
                    })),
                ));
            }
            panel = panel.child(sep());
            panel = panel.child(menu_item(
                "m-edit-mode",
                if self.edit_mode {
                    "✏️ Mod Editare: ON".into()
                } else {
                    "👁️ Mod: Doar citire".into()
                },
                "",
                Box::new(cx.listener(|this, _, _, cx| {
                    this.edit_mode = !this.edit_mode;
                    this.show_settings_menu = false;
                    cx.notify();
                })),
            ));
            panel = panel.child(menu_item(
                "m-changelog",
                format!("📝 Istoric Modificări ({edit_count})"),
                "",
                Box::new(cx.listener(|this, _, _, cx| {
                    this.show_settings_menu = false;
                    this.set_view("changelog", cx);
                })),
            ));
        }

        // Appearance
        panel = panel.child(sep());
        panel = panel.child(menu_item(
            "m-theme-toggle",
            if self.dark_theme {
                "☀️ Comută pe temă Light".into()
            } else {
                "🌙 Comută pe temă Dark".into()
            },
            "",
            Box::new(cx.listener(|this, _, _, cx| {
                this.manual_theme_override = true;
                this.dark_theme = !this.dark_theme;
                let dk = this.dark_theme;
                this.search_input.update(cx, |inp, cx| inp.set_dark(dk, cx));
                this.show_settings_menu = false;
                cx.notify();
            })),
        ));
        panel = panel.child(menu_item(
            "m-theme-sys",
            "🖥️ Urmărește tema sistemului".into(),
            if !self.manual_theme_override {
                "✓"
            } else {
                ""
            },
            Box::new(cx.listener(|this, _, window, cx| {
                this.manual_theme_override = false;
                let sys_dark = matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
                this.dark_theme = sys_dark;
                this.search_input
                    .update(cx, |inp, cx| inp.set_dark(sys_dark, cx));
                this.show_settings_menu = false;
                cx.notify();
            })),
        ));

        // Reference & Legal
        panel = panel.child(sep());
        panel = panel.child(menu_item(
            "m-noms",
            format!("📚 Nomenclatoare ANAF ({XML_SUPPORT_DATE})"),
            "",
            Box::new(cx.listener(|this, _, _, cx| {
                this.show_settings_menu = false;
                this.set_view("nomenclatures", cx);
            })),
        ));
        panel = panel.child(menu_item(
            "m-legal",
            "⚖️ Termeni & Licență".into(),
            "",
            Box::new(cx.listener(|this, _, _, cx| {
                this.show_settings_menu = false;
                this.show_legal_modal = true;
                cx.notify();
            })),
        ));
        panel = panel.child(sep());
        panel = panel.child(menu_item(
            "m-quit",
            "🚪 Ieșire din aplicație".into(),
            "⌘Q",
            Box::new(cx.listener(|_, _, _, cx| {
                cx.quit();
            })),
        ));

        // Full-window transparent click-outside backdrop + anchored popover
        div()
            .id("settings-menu-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.show_settings_menu = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(54.0))
                    .right(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(panel),
            )
            .into_any_element()
    }

    fn render_legal_modal(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .id("legal-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.55))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.show_legal_modal = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("legal-modal-card")
                    .w(px(680.0))
                    .max_h(px(620.0))
                    .rounded(px(12.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .p_4()
                            .border_b_1()
                            .border_color(p.border)
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("⚖️ Termeni și Condiții · Licență (Uz Comercial, Fără Vânzare)"),
                    )
                    .child(
                        div()
                            .id("legal-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p_4()
                            .text_xs()
                            .child(LEGAL_TERMS_TEXT),
                    )
                    .child(
                        div()
                            .p_3()
                            .border_t_1()
                            .border_color(p.border)
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .id("legal-ok")
                                    .px_4()
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .bg(p.primary)
                                    .text_color(p.white)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.show_legal_modal = false;
                                            cx.notify();
                                        }),
                                    )
                                    .child("Am înțeles"),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for D406App {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_mode(self.dark_theme);

        let mut root = div()
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::on_global_key))
            .size_full()
            .text_color(p.text)
            .flex()
            .relative()
            .child(render_grid_background(self.anim_start, self.dark_theme))
            .child(self.render_sidebar(p, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.render_topbar(p, cx))
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .child(self.render_content(p, cx)),
                    ),
            );

        if let Some((msg, is_err)) = &self.status_toast {
            root = root.child(
                div()
                    .id("toast-banner")
                    .absolute()
                    .bottom_4()
                    .right_4()
                    .px_4()
                    .py_2()
                    .rounded(px(8.0))
                    .bg(if *is_err { p.danger } else { p.text })
                    .text_color(if *is_err { p.white } else { p.surface })
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.status_toast = None;
                            cx.notify();
                        }),
                    )
                    .child(msg.clone()),
            );
        }

        if self.show_settings_menu {
            root = root.child(self.render_settings_menu(p, cx));
        }

        if let Some(modal) = &self.save_conflict_modal {
            root = root.child(self.render_save_conflict_modal(modal, p, cx));
        } else if let Some(modal) = &self.edit_modal {
            root = root.child(self.render_edit_modal(modal, p, cx));
        } else if self.show_legal_modal {
            root = root.child(self.render_legal_modal(p, cx));
        }

        root
    }
}

pub fn run_app(cfg: AppConfig) -> Result<(), String> {
    let noms = Store::global();
    let initial_doc = match &cfg.initial_file {
        Some(path) => Some(Document::load_file(path, noms)?),
        None if cfg.no_interactive => {
            return Err(
                "Modul --no-interactive necesită specificarea unui fișier XML SAF-T D406.".into(),
            );
        }
        None => None,
    };

    let win_title = match (&cfg.no_interactive, &initial_doc) {
        (true, Some(d)) => format!("SAF-T D406 — {} (Mod integrat)", d.file_name),
        (false, Some(d)) => format!("FacturaFlow — SAF-T D406 ({})", d.file_name),
        _ => "FacturaFlow — SAF-T D406 Viewer".into(),
    };

    application()
        .with_assets(AppAssets)
        .run(move |cx: &mut App| {
            // Quit the entire process when the last window is closed (macOS & Linux & Windows)
            cx.on_window_closed(|cx, _window_id| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1380.0), px(860.0)), cx);
            let cfg_clone = cfg.clone();
            let doc_clone = initial_doc.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some(win_title.clone().into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| D406App::new(cfg_clone, doc_clone, window, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });

    Ok(())
}

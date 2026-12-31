#![allow(dead_code)]

use crate::saft::xmlnode::{NodeId, XmlTree};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum UndoAction {
    Header {
        field: String,
        value: String,
    },
    Account {
        idx: usize,
        field: String,
        value: String,
    },
    Partner {
        is_customer: bool,
        idx: usize,
        field: String,
        value: String,
    },
    Product {
        idx: usize,
        field: String,
        value: String,
    },
    Tax {
        idx: usize,
        field: String,
        value: String,
    },
    Uom {
        idx: usize,
        field: String,
        value: String,
    },
    Transaction {
        idx: usize,
        field: String,
        value: String,
    },
    GlLine {
        idx: usize,
        field: String,
        value: String,
    },
    Invoice {
        is_sales: bool,
        idx: usize,
        field: String,
        value: String,
    },
    InvoiceLine {
        is_sales: bool,
        inv_idx: usize,
        line_idx: usize,
        field: String,
        value: String,
    },
    Payment {
        idx: usize,
        field: String,
        value: String,
    },
    PaymentLine {
        pay_idx: usize,
        line_idx: usize,
        field: String,
        value: String,
    },
    SyncGlTotals {
        old_debit: f64,
        old_credit: f64,
    },
}

#[derive(Debug, Clone)]
pub struct ChangeEntry {
    pub id: u64,
    pub time: String,
    pub section: String,
    pub target: String,
    pub field: String,
    pub old_value: String,
    pub new_value: String,
    pub undo: UndoAction,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub tree: XmlTree,
    pub file_name: String,
    pub file_path: Option<PathBuf>,
    pub header: Header,
    pub master_files: MasterFiles,
    pub general_ledger: GeneralLedger,
    pub source_documents: SourceDocuments,
    pub audit: AuditReport,
    pub changelog: Vec<ChangeEntry>,
    pub next_change_id: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Header {
    pub node: Option<NodeId>,
    pub comp_node: Option<NodeId>,
    pub addr_node: Option<NodeId>,
    pub contact_node: Option<NodeId>,
    pub person_node: Option<NodeId>,
    pub sel_node: Option<NodeId>,
    pub bank_node: Option<NodeId>,
    pub version: String,
    pub country: String,
    pub region: String,
    pub date_created: String,
    pub software_company: String,
    pub software_id: String,
    pub software_version: String,
    pub currency: String,
    pub period_start: String,
    pub period_end: String,
    pub header_comment: String,
    pub segment_index: String,
    pub total_segments: String,
    pub tax_accounting_basis: String,
    pub tax_entity: String,
    pub company: CompanyInfo,
}

#[derive(Debug, Clone, Default)]
pub struct CompanyInfo {
    pub cui: String,
    pub name: String,
    pub street: String,
    pub street_no: String,
    pub city: String,
    pub region: String,
    pub country: String,
    pub first_name: String,
    pub last_name: String,
    pub telephone: String,
    pub email: String,
    pub iban: String,
}

#[derive(Debug, Clone, Default)]
pub struct MasterFiles {
    pub accounts: Vec<Account>,
    pub taxonomies: Vec<TaxonomyElement>,
    pub customers: Vec<Partner>,
    pub suppliers: Vec<Partner>,
    pub taxes: Vec<TaxEntry>,
    pub uoms: Vec<UomEntry>,
    pub analysis_types: Vec<AnalysisTypeEntry>,
    pub movement_types: Vec<MovementTypeEntry>,
    pub products: Vec<Product>,
    pub physical_stock: Vec<PhysicalStockEntry>,
    pub owners: Vec<OwnerEntry>,
    pub assets: Vec<AssetEntry>,

    pub account_map: HashMap<String, usize>,
    pub customer_map: HashMap<String, usize>,
    pub supplier_map: HashMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct Account {
    pub node: NodeId,
    pub id: String,
    pub description: String,
    pub standard_acc_id: String,
    pub acc_type: String,
    pub open_debit: f64,
    pub open_credit: f64,
    pub close_debit: f64,
    pub close_credit: f64,
    pub variation: f64,
    pub has_non_zero: bool,
}

#[derive(Debug, Clone)]
pub struct TaxonomyElement {
    pub reference: String,
    pub code: String,
    pub cluster_id: String,
    pub cluster_ctx: String,
    pub account_id: String,
}

#[derive(Debug, Clone)]
pub struct Partner {
    pub node: NodeId,
    pub cs_node: Option<NodeId>,
    pub addr_node: Option<NodeId>,
    pub is_customer: bool,
    pub id: String,
    pub reg_no: String,
    pub name: String,
    pub city: String,
    pub country: String,
    pub account_id: String,
    pub open_debit: f64,
    pub open_credit: f64,
    pub close_debit: f64,
    pub close_credit: f64,
    pub has_non_zero: bool,
}

#[derive(Debug, Clone)]
pub struct TaxEntry {
    pub entry_node: NodeId,
    pub detail_node: Option<NodeId>,
    pub tax_type: String,
    pub tax_code: String,
    pub description: String,
    pub percentage: f64,
    pub base_rate: f64,
    pub country: String,
}

#[derive(Debug, Clone)]
pub struct UomEntry {
    pub node: NodeId,
    pub code: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct AnalysisTypeEntry {
    pub analysis_type: String,
    pub type_description: String,
    pub analysis_id: String,
    pub id_description: String,
}

#[derive(Debug, Clone)]
pub struct MovementTypeEntry {
    pub movement_type: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct Product {
    pub node: NodeId,
    pub code: String,
    pub description: String,
    pub commodity_code: String,
    pub uom_base: String,
    pub uom_standard: String,
    pub conversion_factor: String,
}

#[derive(Debug, Clone)]
pub struct PhysicalStockEntry {
    pub warehouse_id: String,
    pub product_code: String,
    pub stock_account_no: String,
    pub uom: String,
    pub unit_price: f64,
    pub open_qty: f64,
    pub open_value: f64,
    pub close_qty: f64,
    pub close_value: f64,
}

#[derive(Debug, Clone)]
pub struct OwnerEntry {
    pub owner_id: String,
    pub reg_no: String,
    pub name: String,
    pub city: String,
    pub country: String,
    pub account_id: String,
}

#[derive(Debug, Clone)]
pub struct AssetEntry {
    pub asset_id: String,
    pub account_id: String,
    pub description: String,
    pub acquisition_date: String,
    pub acq_cost_begin: f64,
    pub acq_cost_end: f64,
    pub depreciation_period: f64,
    pub book_value_end: f64,
}

#[derive(Debug, Clone, Default)]
pub struct GeneralLedger {
    pub node: Option<NodeId>,
    pub declared_entries: i64,
    pub declared_debit: f64,
    pub declared_credit: f64,
    pub calc_debit: f64,
    pub calc_credit: f64,
    pub journals: Vec<Journal>,
    pub transactions: Vec<Transaction>,
    pub lines: Vec<GlLine>,
}

#[derive(Debug, Clone)]
pub struct Journal {
    pub id: String,
    pub description: String,
    pub tx_count: usize,
    pub line_count: usize,
    pub total_debit: f64,
    pub total_credit: f64,
    pub diff: f64,
}

#[derive(Debug, Clone)]
pub struct Transaction {
    pub node: NodeId,
    pub id: String,
    pub journal_id: String,
    pub journal_desc: String,
    pub date: String,
    pub gl_date: String,
    pub description: String,
    pub line_indices: Vec<usize>,
    pub total_debit: f64,
    pub total_credit: f64,
    pub diff: f64,
    pub is_balanced: bool,
}

#[derive(Debug, Clone)]
pub struct GlLine {
    pub node: NodeId,
    pub tx_idx: usize,
    pub record_id: String,
    pub journal_id: String,
    pub transaction_id: String,
    pub transaction_date: String,
    pub account_id: String,
    pub partner_id: String,
    pub partner_name: String,
    pub description: String,
    pub debit: f64,
    pub credit: f64,
    pub currency: String,
    pub tax_code: String,
}

#[derive(Debug, Clone, Default)]
pub struct SourceDocuments {
    pub sales_invoices: InvoiceGroup,
    pub purchase_invoices: InvoiceGroup,
    pub payments: PaymentGroup,
    pub movement_of_goods: MovementGroup,
    pub asset_transactions: AssetTxGroup,
}

#[derive(Debug, Clone, Default)]
pub struct InvoiceGroup {
    pub total_net: f64,
    pub total_tax: f64,
    pub total_gross: f64,
    pub invoices: Vec<Invoice>,
}

#[derive(Debug, Clone)]
pub struct Invoice {
    pub node: NodeId,
    pub info_node: Option<NodeId>,
    pub is_sales: bool,
    pub invoice_no: String,
    pub date: String,
    pub inv_type: String,
    pub account_id: String,
    pub partner_id: String,
    pub partner_name: String,
    pub currency: String,
    pub net: f64,
    pub tax: f64,
    pub gross: f64,
    pub lines: Vec<InvoiceLine>,
}

#[derive(Debug, Clone)]
pub struct InvoiceLine {
    pub node: NodeId,
    pub line_number: String,
    pub account_id: String,
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub amount: f64,
    pub signed_amount: f64,
    pub currency: String,
    pub dc: String,
    pub tax_code: String,
    pub tax_amount: f64,
    pub signed_tax: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PaymentGroup {
    pub total_debit: f64,
    pub total_credit: f64,
    pub payments: Vec<Payment>,
}

#[derive(Debug, Clone)]
pub struct Payment {
    pub node: NodeId,
    pub ref_no: String,
    pub date: String,
    pub method: String,
    pub description: String,
    pub partner_id: String,
    pub partner_name: String,
    pub currency: String,
    pub debit: f64,
    pub credit: f64,
    pub lines: Vec<PaymentLine>,
}

#[derive(Debug, Clone)]
pub struct PaymentLine {
    pub node: NodeId,
    pub line_number: String,
    pub account_id: String,
    pub partner_id: String,
    pub partner_name: String,
    pub dc: String,
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Default)]
pub struct MovementGroup {
    pub movements: Vec<StockMovement>,
}

#[derive(Debug, Clone)]
pub struct StockMovement {
    pub reference: String,
    pub date: String,
    pub movement_type: String,
    pub line_count: usize,
    pub total_qty: f64,
    pub total_value: f64,
}

#[derive(Debug, Clone, Default)]
pub struct AssetTxGroup {
    pub transactions: Vec<AssetTransaction>,
}

#[derive(Debug, Clone)]
pub struct AssetTransaction {
    pub tx_id: String,
    pub asset_id: String,
    pub tx_date: String,
    pub tx_type: String,
    pub description: String,
    pub tx_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditStatus {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct AuditCheck {
    pub status: AuditStatus,
    pub title: String,
    pub desc: String,
    pub action_text: Option<String>,
    pub action_view: Option<String>,
    pub filter_key: Option<String>,
    pub filter_val: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditReport {
    pub checks: Vec<AuditCheck>,
    pub issue_count: usize,
}

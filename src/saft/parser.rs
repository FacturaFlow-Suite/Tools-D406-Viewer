use crate::nomenclatures::Store;
use crate::saft::audit::run_audit;
use crate::saft::model::*;
use crate::saft::xmlnode::{NodeId, XmlTree, atomic_write_file, parse_f64_safe, round2};
use chrono::Local;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const ORDER_HEADER: &[&str] = &[
    "AuditFileVersion",
    "AuditFileCountry",
    "AuditFileRegion",
    "AuditFileDateCreated",
    "SoftwareCompanyName",
    "SoftwareID",
    "SoftwareVersion",
    "Company",
    "DefaultCurrencyCode",
    "SelectionCriteria",
    "HeaderComment",
    "SegmentIndex",
    "TotalSegmentsInsequence",
    "TaxAccountingBasis",
    "TaxEntity",
];
const ORDER_COMPANY: &[&str] = &[
    "RegistrationNumber",
    "Name",
    "Address",
    "Contact",
    "BankAccount",
];
const ORDER_ADDRESS: &[&str] = &[
    "StreetName",
    "Number",
    "AdditionalAddressDetail",
    "City",
    "Region",
    "PostalCode",
    "Country",
    "AddressType",
];
const ORDER_CONTACT: &[&str] = &["ContactPerson", "Telephone", "Email"];
const ORDER_PERSON: &[&str] = &["FirstName", "LastName"];
const ORDER_SELECTION: &[&str] = &["SelectionStartDate", "SelectionEndDate"];
const ORDER_ACCOUNT: &[&str] = &[
    "AccountID",
    "AccountDescription",
    "StandardAccountID",
    "GroupingCategory",
    "GroupingCode",
    "AccountType",
    "AccountCreationDate",
    "OpeningDebitBalance",
    "OpeningCreditBalance",
    "ClosingDebitBalance",
    "ClosingCreditBalance",
];
const ORDER_CUSTOMER: &[&str] = &[
    "CompanyStructure",
    "CustomerID",
    "SelfBillingIndicator",
    "AccountID",
    "OpeningDebitBalance",
    "OpeningCreditBalance",
    "ClosingDebitBalance",
    "ClosingCreditBalance",
];
const ORDER_SUPPLIER: &[&str] = &[
    "CompanyStructure",
    "SupplierID",
    "SelfBillingIndicator",
    "AccountID",
    "OpeningDebitBalance",
    "OpeningCreditBalance",
    "ClosingDebitBalance",
    "ClosingCreditBalance",
];
const ORDER_PRODUCT: &[&str] = &[
    "ProductCode",
    "GoodsServicesID",
    "ProductGroup",
    "Description",
    "ProductCommodityCode",
    "ProductNumberCode",
    "ValuationMethod",
    "UOMBase",
    "UOMStandard",
    "UOMToUOMBaseConversionFactor",
    "Tax",
];
const ORDER_TAX_ENTRY: &[&str] = &["TaxType", "Description", "TaxCodeDetails"];
const ORDER_TAX_DETAIL: &[&str] = &[
    "TaxCode",
    "EffectiveDate",
    "ExpirationDate",
    "Description",
    "TaxPercentage",
    "FlatTaxRate",
    "BaseRate",
    "Country",
    "Region",
];
const ORDER_UOM_ENTRY: &[&str] = &["UnitOfMeasure", "Description"];
const ORDER_TX: &[&str] = &[
    "TransactionID",
    "Period",
    "PeriodYear",
    "TransactionDate",
    "Description",
    "SystemEntryDate",
    "GLPostingDate",
    "CustomerID",
    "SupplierID",
    "TransactionLine",
];
const ORDER_TX_LINE: &[&str] = &[
    "RecordID",
    "AccountID",
    "CustomerID",
    "SupplierID",
    "Description",
    "DebitAmount",
    "CreditAmount",
    "TaxInformation",
];
const ORDER_TAX_INFO: &[&str] = &[
    "TaxType",
    "TaxCode",
    "TaxPercentage",
    "TaxBase",
    "TaxAmount",
];
const ORDER_INVOICE: &[&str] = &[
    "InvoiceNo",
    "CustomerInfo",
    "SupplierInfo",
    "AccountID",
    "InvoiceDate",
    "InvoiceType",
    "SelfBillingIndicator",
    "InvoiceLine",
];
const ORDER_INVOICE_LINE: &[&str] = &[
    "LineNumber",
    "AccountID",
    "ProductCode",
    "Quantity",
    "UnitPrice",
    "TaxPointDate",
    "Description",
    "InvoiceLineAmount",
    "DebitCreditIndicator",
    "TaxInformation",
];
const ORDER_PAYMENT: &[&str] = &[
    "PaymentRefNo",
    "TransactionDate",
    "PaymentMethod",
    "Description",
    "PaymentLine",
];
const ORDER_PAYMENT_LINE: &[&str] = &[
    "LineNumber",
    "AccountID",
    "CustomerID",
    "SupplierID",
    "DebitCreditIndicator",
    "PaymentLineAmount",
    "TaxInformation",
];

impl Document {
    pub fn load_file(path: &Path, noms: &Store) -> Result<Self, String> {
        let raw = fs::read(path).map_err(|e| format!("Nu s-a putut citi fișierul: {e}"))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "D406.xml".to_string());
        let mut doc = Self::parse_bytes(&raw, &name, noms)?;
        doc.file_path = Some(path.to_path_buf());
        Ok(doc)
    }

    pub fn parse_bytes(raw: &[u8], file_name: &str, noms: &Store) -> Result<Self, String> {
        let tree = XmlTree::parse(raw)?;
        let root = tree.root;
        if tree.node(root).local_name != "AuditFile" {
            return Err(format!(
                "XML-ul nu pare să fie un fișier SAF-T (elementul rădăcină este <{}>, nu <AuditFile>).",
                tree.node(root).local_name
            ));
        }

        let header = parse_header(&tree, root);
        let master_files = parse_master_files(&tree, root);
        let general_ledger = parse_general_ledger(&tree, root, &master_files);
        let sd = tree.child(root, "SourceDocuments");
        let source_documents = SourceDocuments {
            sales_invoices: parse_invoices(
                &tree,
                sd.and_then(|s| tree.child(s, "SalesInvoices")),
                true,
                &master_files,
            ),
            purchase_invoices: parse_invoices(
                &tree,
                sd.and_then(|s| tree.child(s, "PurchaseInvoices")),
                false,
                &master_files,
            ),
            payments: parse_payments(
                &tree,
                sd.and_then(|s| tree.child(s, "Payments")),
                &master_files,
            ),
            movement_of_goods: parse_movements(
                &tree,
                sd.and_then(|s| tree.child(s, "MovementOfGoods")),
            ),
            asset_transactions: parse_asset_transactions(
                &tree,
                sd.and_then(|s| tree.child(s, "AssetTransactions")),
            ),
        };

        let mut doc = Document {
            tree,
            file_name: file_name.to_string(),
            file_path: None,
            header,
            master_files,
            general_ledger,
            source_documents,
            audit: AuditReport::default(),
            changelog: Vec::new(),
            next_change_id: 1,
        };
        doc.audit = run_audit(&doc, noms);
        Ok(doc)
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        atomic_write_file(path, &self.tree.serialize())
    }

    pub fn record_change(
        &mut self,
        section: &str,
        target: &str,
        field: &str,
        old_val: String,
        new_val: String,
        undo: UndoAction,
    ) {
        if old_val == new_val {
            return;
        }
        let id = self.next_change_id;
        self.next_change_id += 1;
        let entry = ChangeEntry {
            id,
            time: Local::now().format("%H:%M:%S").to_string(),
            section: section.to_string(),
            target: target.to_string(),
            field: field.to_string(),
            old_value: old_val,
            new_value: new_val,
            undo,
        };
        self.changelog.insert(0, entry);
    }

    #[allow(dead_code)]
    pub fn undo_change(&mut self, id: u64, noms: &Store) -> bool {
        if let Some(pos) = self.changelog.iter().position(|c| c.id == id) {
            let entry = self.changelog.remove(pos);
            self.apply_undo(entry.undo, noms);
            return true;
        }
        false
    }

    pub fn undo_all(&mut self, noms: &Store) {
        let entries: Vec<ChangeEntry> = self.changelog.drain(..).collect();
        for e in entries {
            self.apply_undo(e.undo, noms);
        }
    }

    fn apply_undo(&mut self, action: UndoAction, noms: &Store) {
        match action {
            UndoAction::Header { field, value } => self.update_header_field(&field, &value, noms),
            UndoAction::Account { idx, field, value } => {
                self.update_account_field(idx, &field, &value, noms)
            }
            UndoAction::Partner {
                is_customer,
                idx,
                field,
                value,
            } => self.update_partner_field(is_customer, idx, &field, &value, noms),
            UndoAction::Product { idx, field, value } => {
                self.update_product_field(idx, &field, &value, noms)
            }
            UndoAction::Tax { idx, field, value } => {
                self.update_tax_field(idx, &field, &value, noms)
            }
            UndoAction::Uom { idx, field, value } => {
                self.update_uom_field(idx, &field, &value, noms)
            }
            UndoAction::Transaction { idx, field, value } => {
                self.update_transaction_field(idx, &field, &value, noms)
            }
            UndoAction::GlLine { idx, field, value } => {
                self.update_gl_line_field(idx, &field, &value, noms)
            }
            UndoAction::Invoice {
                is_sales,
                idx,
                field,
                value,
            } => self.update_invoice_field(is_sales, idx, &field, &value, noms),
            UndoAction::InvoiceLine {
                is_sales,
                inv_idx,
                line_idx,
                field,
                value,
            } => self.update_invoice_line_field(is_sales, inv_idx, line_idx, &field, &value, noms),
            UndoAction::Payment { idx, field, value } => {
                self.update_payment_field(idx, &field, &value, noms)
            }
            UndoAction::PaymentLine {
                pay_idx,
                line_idx,
                field,
                value,
            } => self.update_payment_line_field(pay_idx, line_idx, &field, &value, noms),
            UndoAction::SyncGlTotals {
                old_debit,
                old_credit,
            } => {
                self.general_ledger.declared_debit = old_debit;
                self.general_ledger.declared_credit = old_credit;
                if let Some(el) = self.general_ledger.node {
                    self.tree.set_child_text(
                        el,
                        "TotalDebit",
                        &format!("{old_debit:.2}"),
                        &[],
                        false,
                    );
                    self.tree.set_child_text(
                        el,
                        "TotalCredit",
                        &format!("{old_credit:.2}"),
                        &[],
                        false,
                    );
                }
                self.audit = run_audit(self, noms);
            }
        }
    }

    pub fn update_header_field(&mut self, field: &str, value: &str, noms: &Store) {
        let Some(h_node) = self.header.node else {
            return;
        };
        let val = value.trim().to_string();
        let comp = self.header.comp_node.unwrap_or_else(|| {
            let c = self.tree.ensure_child(h_node, "Company", ORDER_HEADER);
            self.header.comp_node = Some(c);
            c
        });

        match field {
            "version" => {
                self.header.version = val.clone();
                self.tree
                    .set_child_text(h_node, "AuditFileVersion", &val, ORDER_HEADER, false);
            }
            "country" => {
                self.header.country = val.clone();
                self.tree
                    .set_child_text(h_node, "AuditFileCountry", &val, ORDER_HEADER, false);
            }
            "region" => {
                self.header.region = val.clone();
                self.tree
                    .set_child_text(h_node, "AuditFileRegion", &val, ORDER_HEADER, false);
            }
            "dateCreated" => {
                self.header.date_created = val.clone();
                self.tree
                    .set_child_text(h_node, "AuditFileDateCreated", &val, ORDER_HEADER, false);
            }
            "softwareCompany" => {
                self.header.software_company = val.clone();
                self.tree
                    .set_child_text(h_node, "SoftwareCompanyName", &val, ORDER_HEADER, false);
            }
            "softwareId" => {
                self.header.software_id = val.clone();
                self.tree
                    .set_child_text(h_node, "SoftwareID", &val, ORDER_HEADER, false);
            }
            "softwareVersion" => {
                self.header.software_version = val.clone();
                self.tree
                    .set_child_text(h_node, "SoftwareVersion", &val, ORDER_HEADER, false);
            }
            "currency" => {
                self.header.currency = val.clone();
                self.tree
                    .set_child_text(h_node, "DefaultCurrencyCode", &val, ORDER_HEADER, false);
            }
            "headerComment" => {
                self.header.header_comment = val.clone();
                self.tree
                    .set_child_text(h_node, "HeaderComment", &val, ORDER_HEADER, false);
            }
            "segmentIndex" => {
                self.header.segment_index = val.clone();
                self.tree
                    .set_child_text(h_node, "SegmentIndex", &val, ORDER_HEADER, false);
            }
            "totalSegments" => {
                self.header.total_segments = val.clone();
                self.tree.set_child_text(
                    h_node,
                    "TotalSegmentsInsequence",
                    &val,
                    ORDER_HEADER,
                    false,
                );
            }
            "taxAccountingBasis" => {
                self.header.tax_accounting_basis = val.clone();
                self.tree
                    .set_child_text(h_node, "TaxAccountingBasis", &val, ORDER_HEADER, false);
            }
            "taxEntity" => {
                self.header.tax_entity = val.clone();
                self.tree
                    .set_child_text(h_node, "TaxEntity", &val, ORDER_HEADER, true);
            }
            "periodStart" | "periodEnd" => {
                let sel = self.header.sel_node.unwrap_or_else(|| {
                    let s = self
                        .tree
                        .ensure_child(h_node, "SelectionCriteria", ORDER_HEADER);
                    self.header.sel_node = Some(s);
                    s
                });
                if field == "periodStart" {
                    self.header.period_start = val.clone();
                    self.tree.set_child_text(
                        sel,
                        "SelectionStartDate",
                        &val,
                        ORDER_SELECTION,
                        false,
                    );
                } else {
                    self.header.period_end = val.clone();
                    self.tree
                        .set_child_text(sel, "SelectionEndDate", &val, ORDER_SELECTION, false);
                }
            }
            "company.cui" => {
                self.header.company.cui = val.clone();
                self.tree
                    .set_child_text(comp, "RegistrationNumber", &val, ORDER_COMPANY, false);
            }
            "company.name" => {
                self.header.company.name = val.clone();
                self.tree
                    .set_child_text(comp, "Name", &val, ORDER_COMPANY, false);
            }
            "company.addr.street"
            | "company.addr.streetNo"
            | "company.addr.city"
            | "company.addr.region"
            | "company.addr.country" => {
                let addr = self.header.addr_node.unwrap_or_else(|| {
                    let a = self.tree.ensure_child(comp, "Address", ORDER_COMPANY);
                    self.header.addr_node = Some(a);
                    a
                });
                match field {
                    "company.addr.street" => {
                        self.header.company.street = val.clone();
                        self.tree
                            .set_child_text(addr, "StreetName", &val, ORDER_ADDRESS, false);
                    }
                    "company.addr.streetNo" => {
                        self.header.company.street_no = val.clone();
                        self.tree
                            .set_child_text(addr, "Number", &val, ORDER_ADDRESS, false);
                    }
                    "company.addr.city" => {
                        self.header.company.city = val.clone();
                        self.tree
                            .set_child_text(addr, "City", &val, ORDER_ADDRESS, false);
                    }
                    "company.addr.region" => {
                        self.header.company.region = val.clone();
                        self.tree
                            .set_child_text(addr, "Region", &val, ORDER_ADDRESS, true);
                    }
                    _ => {
                        self.header.company.country = val.clone();
                        self.tree
                            .set_child_text(addr, "Country", &val, ORDER_ADDRESS, false);
                    }
                }
            }
            "company.firstName" | "company.lastName" => {
                let contact = self.header.contact_node.unwrap_or_else(|| {
                    let c = self.tree.ensure_child(comp, "Contact", ORDER_COMPANY);
                    self.header.contact_node = Some(c);
                    c
                });
                let person = self.header.person_node.unwrap_or_else(|| {
                    let p = self
                        .tree
                        .ensure_child(contact, "ContactPerson", ORDER_CONTACT);
                    self.header.person_node = Some(p);
                    p
                });
                if field == "company.firstName" {
                    self.header.company.first_name = val.clone();
                    self.tree
                        .set_child_text(person, "FirstName", &val, ORDER_PERSON, false);
                } else {
                    self.header.company.last_name = val.clone();
                    self.tree
                        .set_child_text(person, "LastName", &val, ORDER_PERSON, false);
                }
            }
            "company.telephone" | "company.email" => {
                let contact = self.header.contact_node.unwrap_or_else(|| {
                    let c = self.tree.ensure_child(comp, "Contact", ORDER_COMPANY);
                    self.header.contact_node = Some(c);
                    c
                });
                if field == "company.telephone" {
                    self.header.company.telephone = val.clone();
                    self.tree
                        .set_child_text(contact, "Telephone", &val, ORDER_CONTACT, false);
                } else {
                    self.header.company.email = val.clone();
                    self.tree
                        .set_child_text(contact, "Email", &val, ORDER_CONTACT, false);
                }
            }
            "company.iban" => {
                let bank = self.header.bank_node.unwrap_or_else(|| {
                    let b = self.tree.ensure_child(comp, "BankAccount", ORDER_COMPANY);
                    self.header.bank_node = Some(b);
                    b
                });
                self.header.company.iban = val.clone();
                self.tree.set_child_text(
                    bank,
                    "IBANNumber",
                    &val,
                    &["IBANNumber", "BankAccountNumber"],
                    false,
                );
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_account_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.master_files.accounts.len() {
            return;
        }
        let node = self.master_files.accounts[idx].node;
        let val = value.trim().to_string();
        match field {
            "id" => {
                let old_id = self.master_files.accounts[idx].id.clone();
                self.master_files.account_map.remove(&old_id);
                self.master_files.accounts[idx].id = val.clone();
                self.master_files.account_map.insert(val.clone(), idx);
                self.tree
                    .set_child_text(node, "AccountID", &val, ORDER_ACCOUNT, false);
            }
            "description" => {
                self.master_files.accounts[idx].description = val.clone();
                self.tree
                    .set_child_text(node, "AccountDescription", &val, ORDER_ACCOUNT, false);
            }
            "standardId" => {
                self.master_files.accounts[idx].standard_acc_id = val.clone();
                self.tree
                    .set_child_text(node, "StandardAccountID", &val, ORDER_ACCOUNT, true);
            }
            "type" => {
                self.master_files.accounts[idx].acc_type = val.clone();
                self.tree
                    .set_child_text(node, "AccountType", &val, ORDER_ACCOUNT, false);
            }
            "openDebit" => {
                let n = round2(parse_f64_safe(&val));
                self.master_files.accounts[idx].open_debit = n;
                self.tree.set_child_text(
                    node,
                    "OpeningDebitBalance",
                    &format!("{n:.2}"),
                    ORDER_ACCOUNT,
                    false,
                );
            }
            "openCredit" => {
                let n = round2(parse_f64_safe(&val));
                self.master_files.accounts[idx].open_credit = n;
                self.tree.set_child_text(
                    node,
                    "OpeningCreditBalance",
                    &format!("{n:.2}"),
                    ORDER_ACCOUNT,
                    false,
                );
            }
            "closeDebit" => {
                let n = round2(parse_f64_safe(&val));
                self.master_files.accounts[idx].close_debit = n;
                self.tree.set_child_text(
                    node,
                    "ClosingDebitBalance",
                    &format!("{n:.2}"),
                    ORDER_ACCOUNT,
                    false,
                );
            }
            "closeCredit" => {
                let n = round2(parse_f64_safe(&val));
                self.master_files.accounts[idx].close_credit = n;
                self.tree.set_child_text(
                    node,
                    "ClosingCreditBalance",
                    &format!("{n:.2}"),
                    ORDER_ACCOUNT,
                    false,
                );
            }
            _ => {}
        }
        let a = &mut self.master_files.accounts[idx];
        a.variation = round2((a.close_debit - a.close_credit) - (a.open_debit - a.open_credit));
        a.has_non_zero = a.open_debit != 0.0
            || a.open_credit != 0.0
            || a.close_debit != 0.0
            || a.close_credit != 0.0;
        self.audit = run_audit(self, noms);
    }

    pub fn update_partner_field(
        &mut self,
        is_customer: bool,
        idx: usize,
        field: &str,
        value: &str,
        noms: &Store,
    ) {
        let list = if is_customer {
            &mut self.master_files.customers
        } else {
            &mut self.master_files.suppliers
        };
        if idx >= list.len() {
            return;
        }
        let node = list[idx].node;
        let order = if is_customer {
            ORDER_CUSTOMER
        } else {
            ORDER_SUPPLIER
        };
        let id_tag = if is_customer {
            "CustomerID"
        } else {
            "SupplierID"
        };
        let cs = list[idx].cs_node.unwrap_or_else(|| {
            let c = self.tree.ensure_child(node, "CompanyStructure", order);
            list[idx].cs_node = Some(c);
            c
        });
        let val = value.trim().to_string();
        match field {
            "id" => {
                list[idx].id = val.clone();
                self.tree.set_child_text(node, id_tag, &val, order, false);
            }
            "name" => {
                list[idx].name = val.clone();
                self.tree
                    .set_child_text(cs, "Name", &val, ORDER_COMPANY, false);
            }
            "city" | "country" => {
                let addr = list[idx].addr_node.unwrap_or_else(|| {
                    let a = self.tree.ensure_child(cs, "Address", ORDER_COMPANY);
                    list[idx].addr_node = Some(a);
                    a
                });
                if field == "city" {
                    list[idx].city = val.clone();
                    self.tree
                        .set_child_text(addr, "City", &val, ORDER_ADDRESS, false);
                } else {
                    list[idx].country = val.clone();
                    self.tree
                        .set_child_text(addr, "Country", &val, ORDER_ADDRESS, false);
                }
            }
            "accountId" => {
                list[idx].account_id = val.clone();
                self.tree
                    .set_child_text(node, "AccountID", &val, order, false);
            }
            "openDebit" => {
                let n = round2(parse_f64_safe(&val));
                list[idx].open_debit = n;
                self.tree.set_child_text(
                    node,
                    "OpeningDebitBalance",
                    &format!("{n:.2}"),
                    order,
                    false,
                );
            }
            "openCredit" => {
                let n = round2(parse_f64_safe(&val));
                list[idx].open_credit = n;
                self.tree.set_child_text(
                    node,
                    "OpeningCreditBalance",
                    &format!("{n:.2}"),
                    order,
                    false,
                );
            }
            "closeDebit" => {
                let n = round2(parse_f64_safe(&val));
                list[idx].close_debit = n;
                self.tree.set_child_text(
                    node,
                    "ClosingDebitBalance",
                    &format!("{n:.2}"),
                    order,
                    false,
                );
            }
            "closeCredit" => {
                let n = round2(parse_f64_safe(&val));
                list[idx].close_credit = n;
                self.tree.set_child_text(
                    node,
                    "ClosingCreditBalance",
                    &format!("{n:.2}"),
                    order,
                    false,
                );
            }
            _ => {}
        }
        let p = &mut list[idx];
        p.has_non_zero = p.open_debit != 0.0
            || p.open_credit != 0.0
            || p.close_debit != 0.0
            || p.close_credit != 0.0;
        self.audit = run_audit(self, noms);
    }

    pub fn update_product_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.master_files.products.len() {
            return;
        }
        let node = self.master_files.products[idx].node;
        let val = value.trim().to_string();
        let p = &mut self.master_files.products[idx];
        match field {
            "code" => {
                p.code = val.clone();
                self.tree
                    .set_child_text(node, "ProductCode", &val, ORDER_PRODUCT, false);
            }
            "description" => {
                p.description = val.clone();
                self.tree
                    .set_child_text(node, "Description", &val, ORDER_PRODUCT, false);
            }
            "commodityCode" => {
                p.commodity_code = val.clone();
                self.tree
                    .set_child_text(node, "ProductCommodityCode", &val, ORDER_PRODUCT, false);
            }
            "uomBase" => {
                p.uom_base = val.clone();
                self.tree
                    .set_child_text(node, "UOMBase", &val, ORDER_PRODUCT, false);
            }
            "uomStandard" => {
                p.uom_standard = val.clone();
                self.tree
                    .set_child_text(node, "UOMStandard", &val, ORDER_PRODUCT, false);
            }
            "conversionFactor" => {
                p.conversion_factor = val.clone();
                self.tree.set_child_text(
                    node,
                    "UOMToUOMBaseConversionFactor",
                    &val,
                    ORDER_PRODUCT,
                    false,
                );
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_tax_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.master_files.taxes.len() {
            return;
        }
        let entry_node = self.master_files.taxes[idx].entry_node;
        let detail_node = self.master_files.taxes[idx].detail_node;
        let val = value.trim().to_string();
        let t = &mut self.master_files.taxes[idx];
        if field == "taxType" {
            t.tax_type = val.clone();
            self.tree
                .set_child_text(entry_node, "TaxType", &val, ORDER_TAX_ENTRY, false);
        } else if let Some(dn) = detail_node {
            match field {
                "taxCode" => {
                    t.tax_code = val.clone();
                    self.tree
                        .set_child_text(dn, "TaxCode", &val, ORDER_TAX_DETAIL, false);
                }
                "description" => {
                    t.description = val.clone();
                    self.tree
                        .set_child_text(dn, "Description", &val, ORDER_TAX_DETAIL, false);
                }
                "percentage" => {
                    let n = round2(parse_f64_safe(&val));
                    t.percentage = n;
                    self.tree.set_child_text(
                        dn,
                        "TaxPercentage",
                        &format!("{n:.2}"),
                        ORDER_TAX_DETAIL,
                        false,
                    );
                }
                "baseRate" => {
                    let n = parse_f64_safe(&val);
                    t.base_rate = n;
                    self.tree.set_child_text(
                        dn,
                        "BaseRate",
                        &format!("{n:.4}"),
                        ORDER_TAX_DETAIL,
                        false,
                    );
                }
                "country" => {
                    t.country = val.clone();
                    self.tree
                        .set_child_text(dn, "Country", &val, ORDER_TAX_DETAIL, false);
                }
                _ => {}
            }
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_uom_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.master_files.uoms.len() {
            return;
        }
        let node = self.master_files.uoms[idx].node;
        let val = value.trim().to_string();
        if field == "code" {
            self.master_files.uoms[idx].code = val.clone();
            self.tree
                .set_child_text(node, "UnitOfMeasure", &val, ORDER_UOM_ENTRY, false);
        } else if field == "description" {
            self.master_files.uoms[idx].description = val.clone();
            self.tree
                .set_child_text(node, "Description", &val, ORDER_UOM_ENTRY, false);
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_transaction_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.general_ledger.transactions.len() {
            return;
        }
        let node = self.general_ledger.transactions[idx].node;
        let val = value.trim().to_string();
        let line_indices = self.general_ledger.transactions[idx].line_indices.clone();
        match field {
            "id" => {
                self.general_ledger.transactions[idx].id = val.clone();
                for li in line_indices {
                    self.general_ledger.lines[li].transaction_id = val.clone();
                }
                self.tree
                    .set_child_text(node, "TransactionID", &val, ORDER_TX, false);
            }
            "date" => {
                self.general_ledger.transactions[idx].date = val.clone();
                for li in line_indices {
                    self.general_ledger.lines[li].transaction_date = val.clone();
                }
                self.tree
                    .set_child_text(node, "TransactionDate", &val, ORDER_TX, false);
            }
            "glDate" => {
                self.general_ledger.transactions[idx].gl_date = val.clone();
                self.tree
                    .set_child_text(node, "GLPostingDate", &val, ORDER_TX, false);
            }
            "description" => {
                self.general_ledger.transactions[idx].description = val.clone();
                self.tree
                    .set_child_text(node, "Description", &val, ORDER_TX, false);
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_gl_line_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.general_ledger.lines.len() {
            return;
        }
        let node = self.general_ledger.lines[idx].node;
        let cur = self.general_ledger.lines[idx].currency.clone();
        let val = value.trim().to_string();
        match field {
            "accountId" => {
                self.general_ledger.lines[idx].account_id = val.clone();
                self.tree
                    .set_child_text(node, "AccountID", &val, ORDER_TX_LINE, false);
            }
            "description" => {
                self.general_ledger.lines[idx].description = val.clone();
                self.tree
                    .set_child_text(node, "Description", &val, ORDER_TX_LINE, false);
            }
            "debit" => {
                let n = round2(parse_f64_safe(&val));
                self.general_ledger.lines[idx].debit = n;
                self.tree
                    .set_amount_wrapper(node, "DebitAmount", n, &cur, ORDER_TX_LINE, true);
                self.recalc_gl();
            }
            "credit" => {
                let n = round2(parse_f64_safe(&val));
                self.general_ledger.lines[idx].credit = n;
                self.tree
                    .set_amount_wrapper(node, "CreditAmount", n, &cur, ORDER_TX_LINE, true);
                self.recalc_gl();
            }
            "taxCode" => {
                self.general_ledger.lines[idx].tax_code = val.clone();
                let tax_el = self
                    .tree
                    .ensure_child(node, "TaxInformation", ORDER_TX_LINE);
                self.tree
                    .set_child_text(tax_el, "TaxCode", &val, ORDER_TAX_INFO, false);
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn recalc_gl(&mut self) {
        for j in &mut self.general_ledger.journals {
            j.total_debit = 0.0;
            j.total_credit = 0.0;
        }
        let j_map: HashMap<String, usize> = self
            .general_ledger
            .journals
            .iter()
            .enumerate()
            .map(|(i, j)| (j.id.clone(), i))
            .collect();
        let (mut calc_d, mut calc_c) = (0.0, 0.0);
        for tx in &mut self.general_ledger.transactions {
            let (mut td, mut tc) = (0.0, 0.0);
            for &li in &tx.line_indices {
                td += self.general_ledger.lines[li].debit;
                tc += self.general_ledger.lines[li].credit;
            }
            tx.total_debit = round2(td);
            tx.total_credit = round2(tc);
            tx.diff = round2(tx.total_debit - tx.total_credit);
            tx.is_balanced = tx.diff.abs() < 0.01;
            calc_d += tx.total_debit;
            calc_c += tx.total_credit;
            if let Some(&ji) = j_map.get(&tx.journal_id) {
                let j = &mut self.general_ledger.journals[ji];
                j.total_debit = round2(j.total_debit + tx.total_debit);
                j.total_credit = round2(j.total_credit + tx.total_credit);
                j.diff = round2(j.total_debit - j.total_credit);
            }
        }
        self.general_ledger.calc_debit = round2(calc_d);
        self.general_ledger.calc_credit = round2(calc_c);
    }

    pub fn sync_gl_totals(&mut self, noms: &Store) -> (f64, f64, f64, f64) {
        let old_d = self.general_ledger.declared_debit;
        let old_c = self.general_ledger.declared_credit;
        self.recalc_gl();
        let new_d = self.general_ledger.calc_debit;
        let new_c = self.general_ledger.calc_credit;
        self.general_ledger.declared_debit = new_d;
        self.general_ledger.declared_credit = new_c;
        if let Some(el) = self.general_ledger.node {
            self.tree
                .set_child_text(el, "TotalDebit", &format!("{new_d:.2}"), &[], false);
            self.tree
                .set_child_text(el, "TotalCredit", &format!("{new_c:.2}"), &[], false);
        }
        self.audit = run_audit(self, noms);
        (old_d, old_c, new_d, new_c)
    }

    pub fn update_invoice_field(
        &mut self,
        is_sales: bool,
        idx: usize,
        field: &str,
        value: &str,
        noms: &Store,
    ) {
        let grp = if is_sales {
            &mut self.source_documents.sales_invoices
        } else {
            &mut self.source_documents.purchase_invoices
        };
        if idx >= grp.invoices.len() {
            return;
        }
        let node = grp.invoices[idx].node;
        let info_node = grp.invoices[idx].info_node;
        let val = value.trim().to_string();
        match field {
            "invoiceNo" => {
                grp.invoices[idx].invoice_no = val.clone();
                self.tree
                    .set_child_text(node, "InvoiceNo", &val, ORDER_INVOICE, false);
            }
            "date" => {
                grp.invoices[idx].date = val.clone();
                self.tree
                    .set_child_text(node, "InvoiceDate", &val, ORDER_INVOICE, false);
            }
            "type" => {
                grp.invoices[idx].inv_type = val.clone();
                self.tree
                    .set_child_text(node, "InvoiceType", &val, ORDER_INVOICE, false);
            }
            "accountId" => {
                grp.invoices[idx].account_id = val.clone();
                self.tree
                    .set_child_text(node, "AccountID", &val, ORDER_INVOICE, false);
            }
            "partnerId" => {
                grp.invoices[idx].partner_id = val.clone();
                if let Some(inf) = info_node {
                    let tag = if is_sales { "CustomerID" } else { "SupplierID" };
                    self.tree
                        .set_child_text(inf, tag, &val, &[tag, "BillingAddress"], false);
                }
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_invoice_line_field(
        &mut self,
        is_sales: bool,
        inv_idx: usize,
        line_idx: usize,
        field: &str,
        value: &str,
        noms: &Store,
    ) {
        let grp = if is_sales {
            &mut self.source_documents.sales_invoices
        } else {
            &mut self.source_documents.purchase_invoices
        };
        if inv_idx >= grp.invoices.len() || line_idx >= grp.invoices[inv_idx].lines.len() {
            return;
        }
        let node = grp.invoices[inv_idx].lines[line_idx].node;
        let cur = grp.invoices[inv_idx].lines[line_idx].currency.clone();
        let val = value.trim().to_string();
        let ln = &mut grp.invoices[inv_idx].lines[line_idx];
        match field {
            "accountId" => {
                ln.account_id = val.clone();
                self.tree
                    .set_child_text(node, "AccountID", &val, ORDER_INVOICE_LINE, false);
            }
            "description" => {
                ln.description = val.clone();
                self.tree
                    .set_child_text(node, "Description", &val, ORDER_INVOICE_LINE, false);
            }
            "quantity" => {
                let n = parse_f64_safe(&val);
                ln.quantity = n;
                self.tree.set_child_text(
                    node,
                    "Quantity",
                    &format!("{n:.6}"),
                    ORDER_INVOICE_LINE,
                    false,
                );
            }
            "unitPrice" => {
                let n = round2(parse_f64_safe(&val));
                ln.unit_price = n;
                self.tree.set_child_text(
                    node,
                    "UnitPrice",
                    &format!("{n:.2}"),
                    ORDER_INVOICE_LINE,
                    false,
                );
            }
            "amount" => {
                let n = round2(parse_f64_safe(&val).abs());
                ln.amount = n;
                self.tree.set_amount_wrapper(
                    node,
                    "InvoiceLineAmount",
                    n,
                    &cur,
                    ORDER_INVOICE_LINE,
                    false,
                );
            }
            "taxAmount" => {
                let n = round2(parse_f64_safe(&val).abs());
                ln.tax_amount = n;
                let tax_el = self
                    .tree
                    .ensure_child(node, "TaxInformation", ORDER_INVOICE_LINE);
                self.tree
                    .set_amount_wrapper(tax_el, "TaxAmount", n, &cur, ORDER_TAX_INFO, false);
            }
            "taxCode" => {
                ln.tax_code = val.clone();
                let tax_el = self
                    .tree
                    .ensure_child(node, "TaxInformation", ORDER_INVOICE_LINE);
                self.tree
                    .set_child_text(tax_el, "TaxCode", &val, ORDER_TAX_INFO, false);
            }
            "dc" => {
                ln.dc = val.clone();
                self.tree.set_child_text(
                    node,
                    "DebitCreditIndicator",
                    &val,
                    ORDER_INVOICE_LINE,
                    false,
                );
            }
            _ => {}
        }
        recalc_invoice_group(grp, is_sales);
        self.audit = run_audit(self, noms);
    }

    pub fn update_payment_field(&mut self, idx: usize, field: &str, value: &str, noms: &Store) {
        if idx >= self.source_documents.payments.payments.len() {
            return;
        }
        let node = self.source_documents.payments.payments[idx].node;
        let val = value.trim().to_string();
        let p = &mut self.source_documents.payments.payments[idx];
        match field {
            "refNo" => {
                p.ref_no = val.clone();
                self.tree
                    .set_child_text(node, "PaymentRefNo", &val, ORDER_PAYMENT, false);
            }
            "date" => {
                p.date = val.clone();
                self.tree
                    .set_child_text(node, "TransactionDate", &val, ORDER_PAYMENT, false);
            }
            "method" => {
                p.method = val.clone();
                self.tree
                    .set_child_text(node, "PaymentMethod", &val, ORDER_PAYMENT, false);
            }
            "description" => {
                p.description = val.clone();
                self.tree
                    .set_child_text(node, "Description", &val, ORDER_PAYMENT, false);
            }
            _ => {}
        }
        self.audit = run_audit(self, noms);
    }

    pub fn update_payment_line_field(
        &mut self,
        pay_idx: usize,
        line_idx: usize,
        field: &str,
        value: &str,
        noms: &Store,
    ) {
        let grp = &mut self.source_documents.payments;
        if pay_idx >= grp.payments.len() || line_idx >= grp.payments[pay_idx].lines.len() {
            return;
        }
        let node = grp.payments[pay_idx].lines[line_idx].node;
        let cur = grp.payments[pay_idx].lines[line_idx].currency.clone();
        let val = value.trim().to_string();
        let ln = &mut grp.payments[pay_idx].lines[line_idx];
        match field {
            "accountId" => {
                ln.account_id = val.clone();
                self.tree
                    .set_child_text(node, "AccountID", &val, ORDER_PAYMENT_LINE, false);
            }
            "dc" => {
                ln.dc = val.clone();
                self.tree.set_child_text(
                    node,
                    "DebitCreditIndicator",
                    &val,
                    ORDER_PAYMENT_LINE,
                    false,
                );
            }
            "amount" => {
                let n = round2(parse_f64_safe(&val));
                ln.amount = n;
                self.tree.set_amount_wrapper(
                    node,
                    "PaymentLineAmount",
                    n,
                    &cur,
                    ORDER_PAYMENT_LINE,
                    false,
                );
            }
            _ => {}
        }
        recalc_payment_group(grp);
        self.audit = run_audit(self, noms);
    }
}

fn recalc_invoice_group(grp: &mut InvoiceGroup, is_sales: bool) {
    let (mut gn, mut gt) = (0.0, 0.0);
    for inv in &mut grp.invoices {
        let (mut net, mut tax) = (0.0, 0.0);
        for l in &mut inv.lines {
            let sign = if (is_sales && l.dc == "D") || (!is_sales && l.dc == "C") {
                -1.0
            } else {
                1.0
            };
            l.signed_amount = round2(l.amount * sign);
            l.signed_tax = round2(l.tax_amount * sign);
            net += l.signed_amount;
            tax += l.signed_tax;
        }
        inv.net = round2(net);
        inv.tax = round2(tax);
        inv.gross = round2(inv.net + inv.tax);
        gn += inv.net;
        gt += inv.tax;
    }
    grp.total_net = round2(gn);
    grp.total_tax = round2(gt);
    grp.total_gross = round2(grp.total_net + grp.total_tax);
}

fn recalc_payment_group(grp: &mut PaymentGroup) {
    let (mut gd, mut gc) = (0.0, 0.0);
    for p in &mut grp.payments {
        let (mut pd, mut pc) = (0.0, 0.0);
        for l in &p.lines {
            if l.dc == "D" {
                pd += l.amount;
            } else if l.dc == "C" {
                pc += l.amount;
            }
        }
        p.debit = round2(pd);
        p.credit = round2(pc);
        gd += p.debit;
        gc += p.credit;
    }
    grp.total_debit = round2(gd);
    grp.total_credit = round2(gc);
}

fn parse_amount(tree: &XmlTree, node: Option<NodeId>) -> (f64, String) {
    match node {
        Some(n) => (
            tree.child_f64(n, "Amount"),
            tree.child_text(n, "CurrencyCode"),
        ),
        None => (0.0, String::new()),
    }
}

fn parse_header(tree: &XmlTree, root: NodeId) -> Header {
    let Some(h) = tree.child(root, "Header") else {
        return Header {
            currency: "RON".into(),
            ..Default::default()
        };
    };
    let comp = tree.child(h, "Company");
    let addr = comp.and_then(|c| tree.child(c, "Address"));
    let contact = comp.and_then(|c| tree.child(c, "Contact"));
    let person = contact.and_then(|c| tree.child(c, "ContactPerson"));
    let sel = tree.child(h, "SelectionCriteria");
    let bank = comp.and_then(|c| tree.child(c, "BankAccount"));
    let cur = {
        let c = tree.child_text(h, "DefaultCurrencyCode");
        if c.is_empty() { "RON".to_string() } else { c }
    };
    let iban = {
        let i = tree.child_opt_text(bank, "IBANNumber");
        if i.is_empty() {
            tree.child_opt_text(bank, "BankAccountNumber")
        } else {
            i
        }
    };
    Header {
        node: Some(h),
        comp_node: comp,
        addr_node: addr,
        contact_node: contact,
        person_node: person,
        sel_node: sel,
        bank_node: bank,
        version: tree.child_text(h, "AuditFileVersion"),
        country: tree.child_text(h, "AuditFileCountry"),
        region: tree.child_text(h, "AuditFileRegion"),
        date_created: tree.child_text(h, "AuditFileDateCreated"),
        software_company: tree.child_text(h, "SoftwareCompanyName"),
        software_id: tree.child_text(h, "SoftwareID"),
        software_version: tree.child_text(h, "SoftwareVersion"),
        currency: cur,
        period_start: tree.child_opt_text(sel, "SelectionStartDate"),
        period_end: tree.child_opt_text(sel, "SelectionEndDate"),
        header_comment: tree.child_text(h, "HeaderComment"),
        segment_index: tree.child_text(h, "SegmentIndex"),
        total_segments: tree.child_text(h, "TotalSegmentsInsequence"),
        tax_accounting_basis: tree.child_text(h, "TaxAccountingBasis"),
        tax_entity: tree.child_text(h, "TaxEntity"),
        company: CompanyInfo {
            cui: tree.child_opt_text(comp, "RegistrationNumber"),
            name: tree.child_opt_text(comp, "Name"),
            street: tree.child_opt_text(addr, "StreetName"),
            street_no: tree.child_opt_text(addr, "Number"),
            city: tree.child_opt_text(addr, "City"),
            region: tree.child_opt_text(addr, "Region"),
            country: tree.child_opt_text(addr, "Country"),
            first_name: tree.child_opt_text(person, "FirstName"),
            last_name: tree.child_opt_text(person, "LastName"),
            telephone: tree.child_opt_text(contact, "Telephone"),
            email: tree.child_opt_text(contact, "Email"),
            iban,
        },
    }
}

fn parse_master_files(tree: &XmlTree, root: NodeId) -> MasterFiles {
    let mut mf = MasterFiles::default();
    let Some(el) = tree.child(root, "MasterFiles") else {
        return mf;
    };

    if let Some(gla) = tree.child(el, "GeneralLedgerAccounts") {
        for acc in tree.children_named(gla, "Account") {
            let od = tree.child_f64(acc, "OpeningDebitBalance");
            let oc = tree.child_f64(acc, "OpeningCreditBalance");
            let cd = tree.child_f64(acc, "ClosingDebitBalance");
            let cc = tree.child_f64(acc, "ClosingCreditBalance");
            let id = tree.child_text(acc, "AccountID");
            let idx = mf.accounts.len();
            if !id.is_empty() {
                mf.account_map.entry(id.clone()).or_insert(idx);
            }
            mf.accounts.push(Account {
                node: acc,
                id,
                description: tree.child_text(acc, "AccountDescription"),
                standard_acc_id: tree.child_text(acc, "StandardAccountID"),
                acc_type: tree.child_text(acc, "AccountType"),
                open_debit: od,
                open_credit: oc,
                close_debit: cd,
                close_credit: cc,
                variation: round2((cd - cc) - (od - oc)),
                has_non_zero: od != 0.0 || oc != 0.0 || cd != 0.0 || cc != 0.0,
            });
        }
    }

    if let Some(taxs) = tree.child(el, "Taxonomies") {
        for t in tree.children_named(taxs, "Taxonomy") {
            let reference = tree.child_text(t, "TaxonomyReference");
            for te in tree.children_named(t, "TaxonomyElement") {
                mf.taxonomies.push(TaxonomyElement {
                    reference: reference.clone(),
                    code: tree.child_text(te, "TaxonomyCode"),
                    cluster_id: tree.child_text(te, "TaxonomyClusterID"),
                    cluster_ctx: tree.child_text(te, "TaxonomyClusterContextID"),
                    account_id: tree.child_text(te, "AccountID"),
                });
            }
        }
    }

    if let Some(custs) = tree.child(el, "Customers") {
        for c in tree.children_named(custs, "Customer") {
            let cs = tree.child(c, "CompanyStructure");
            let addr = cs.and_then(|x| tree.child(x, "Address"));
            let id = tree.child_text(c, "CustomerID");
            let reg_no = tree.child_opt_text(cs, "RegistrationNumber");
            let od = tree.child_f64(c, "OpeningDebitBalance");
            let oc = tree.child_f64(c, "OpeningCreditBalance");
            let cd = tree.child_f64(c, "ClosingDebitBalance");
            let cc = tree.child_f64(c, "ClosingCreditBalance");
            let idx = mf.customers.len();
            if !id.is_empty() {
                mf.customer_map.insert(id.clone(), idx);
            }
            if !reg_no.is_empty() {
                mf.customer_map.entry(reg_no.clone()).or_insert(idx);
            }
            mf.customers.push(Partner {
                node: c,
                cs_node: cs,
                addr_node: addr,
                is_customer: true,
                id,
                reg_no,
                name: tree.child_opt_text(cs, "Name"),
                city: tree.child_opt_text(addr, "City"),
                country: tree.child_opt_text(addr, "Country"),
                account_id: tree.child_text(c, "AccountID"),
                open_debit: od,
                open_credit: oc,
                close_debit: cd,
                close_credit: cc,
                has_non_zero: od != 0.0 || oc != 0.0 || cd != 0.0 || cc != 0.0,
            });
        }
    }

    if let Some(sups) = tree.child(el, "Suppliers") {
        for s in tree.children_named(sups, "Supplier") {
            let cs = tree.child(s, "CompanyStructure");
            let addr = cs.and_then(|x| tree.child(x, "Address"));
            let id = tree.child_text(s, "SupplierID");
            let reg_no = tree.child_opt_text(cs, "RegistrationNumber");
            let od = tree.child_f64(s, "OpeningDebitBalance");
            let oc = tree.child_f64(s, "OpeningCreditBalance");
            let cd = tree.child_f64(s, "ClosingDebitBalance");
            let cc = tree.child_f64(s, "ClosingCreditBalance");
            let idx = mf.suppliers.len();
            if !id.is_empty() {
                mf.supplier_map.insert(id.clone(), idx);
            }
            if !reg_no.is_empty() {
                mf.supplier_map.entry(reg_no.clone()).or_insert(idx);
            }
            mf.suppliers.push(Partner {
                node: s,
                cs_node: cs,
                addr_node: addr,
                is_customer: false,
                id,
                reg_no,
                name: tree.child_opt_text(cs, "Name"),
                city: tree.child_opt_text(addr, "City"),
                country: tree.child_opt_text(addr, "Country"),
                account_id: tree.child_text(s, "AccountID"),
                open_debit: od,
                open_credit: oc,
                close_debit: cd,
                close_credit: cc,
                has_non_zero: od != 0.0 || oc != 0.0 || cd != 0.0 || cc != 0.0,
            });
        }
    }

    if let Some(tt) = tree.child(el, "TaxTable") {
        for entry in tree.children_named(tt, "TaxTableEntry") {
            let tax_type = tree.child_text(entry, "TaxType");
            let entry_desc = tree.child_text(entry, "Description");
            let details = tree.children_named(entry, "TaxCodeDetails");
            if details.is_empty() {
                mf.taxes.push(TaxEntry {
                    entry_node: entry,
                    detail_node: None,
                    tax_type,
                    tax_code: String::new(),
                    description: entry_desc,
                    percentage: 0.0,
                    base_rate: 0.0,
                    country: String::new(),
                });
            } else {
                for d in details {
                    let desc = tree.child_text(d, "Description");
                    mf.taxes.push(TaxEntry {
                        entry_node: entry,
                        detail_node: Some(d),
                        tax_type: tax_type.clone(),
                        tax_code: tree.child_text(d, "TaxCode"),
                        description: if desc.is_empty() {
                            entry_desc.clone()
                        } else {
                            desc
                        },
                        percentage: tree.child_f64(d, "TaxPercentage"),
                        base_rate: tree.child_f64(d, "BaseRate"),
                        country: tree.child_text(d, "Country"),
                    });
                }
            }
        }
    }

    if let Some(ut) = tree.child(el, "UOMTable") {
        for u in tree.children_named(ut, "UOMTableEntry") {
            mf.uoms.push(UomEntry {
                node: u,
                code: tree.child_text(u, "UnitOfMeasure"),
                description: tree.child_text(u, "Description"),
            });
        }
    }

    if let Some(at) = tree.child(el, "AnalysisTypeTable") {
        for a in tree.children_named(at, "AnalysisTypeTableEntry") {
            mf.analysis_types.push(AnalysisTypeEntry {
                analysis_type: tree.child_text(a, "AnalysisType"),
                type_description: tree.child_text(a, "AnalysisTypeDescription"),
                analysis_id: tree.child_text(a, "AnalysisID"),
                id_description: tree.child_text(a, "AnalysisIDDescription"),
            });
        }
    }

    if let Some(mt) = tree.child(el, "MovementTypeTable") {
        for m in tree.children_named(mt, "MovementTypeTableEntry") {
            mf.movement_types.push(MovementTypeEntry {
                movement_type: tree.child_text(m, "MovementType"),
                description: tree.child_text(m, "Description"),
            });
        }
    }

    if let Some(prods) = tree.child(el, "Products") {
        for p in tree.children_named(prods, "Product") {
            mf.products.push(Product {
                node: p,
                code: tree.child_text(p, "ProductCode"),
                description: tree.child_text(p, "Description"),
                commodity_code: tree.child_text(p, "ProductCommodityCode"),
                uom_base: tree.child_text(p, "UOMBase"),
                uom_standard: tree.child_text(p, "UOMStandard"),
                conversion_factor: tree.child_text(p, "UOMToUOMBaseConversionFactor"),
            });
        }
    }

    if let Some(ps) = tree.child(el, "PhysicalStock") {
        for e in tree.children_named(ps, "PhysicalStockEntry") {
            mf.physical_stock.push(PhysicalStockEntry {
                warehouse_id: tree.child_text(e, "WarehouseID"),
                product_code: tree.child_text(e, "ProductCode"),
                stock_account_no: tree.child_text(e, "StockAccountNo"),
                uom: tree.child_text(e, "UOMPhysicalStock"),
                unit_price: tree.child_f64(e, "UnitPrice"),
                open_qty: tree.child_f64(e, "OpeningStockQuantity"),
                open_value: tree.child_f64(e, "OpeningStockValue"),
                close_qty: tree.child_f64(e, "ClosingStockQuantity"),
                close_value: tree.child_f64(e, "ClosingStockValue"),
            });
        }
    }

    if let Some(owners) = tree.child(el, "Owners") {
        for o in tree.children_named(owners, "Owner") {
            let cs = tree.child(o, "CompanyStructure");
            let addr = cs.and_then(|x| tree.child(x, "Address"));
            mf.owners.push(OwnerEntry {
                owner_id: tree.child_text(o, "OwnerID"),
                reg_no: tree.child_opt_text(cs, "RegistrationNumber"),
                name: tree.child_opt_text(cs, "Name"),
                city: tree.child_opt_text(addr, "City"),
                country: tree.child_opt_text(addr, "Country"),
                account_id: tree.child_text(o, "AccountID"),
            });
        }
    }

    if let Some(assets) = tree.child(el, "Assets") {
        for a in tree.children_named(assets, "Asset") {
            let val = tree
                .child(a, "Valuations")
                .and_then(|v| tree.child(v, "Valuation"));
            mf.assets.push(AssetEntry {
                asset_id: tree.child_text(a, "AssetID"),
                account_id: tree.child_text(a, "AccountID"),
                description: tree.child_text(a, "Description"),
                acquisition_date: tree.child_text(a, "DateOfAcquisition"),
                acq_cost_begin: tree.child_opt_f64(val, "AcquisitionAndProductionCostsBegin"),
                acq_cost_end: tree.child_opt_f64(val, "AcquisitionAndProductionCostsEnd"),
                depreciation_period: tree.child_opt_f64(val, "DepreciationForPeriod"),
                book_value_end: tree.child_opt_f64(val, "BookValueEnd"),
            });
        }
    }

    mf
}

fn parse_general_ledger(tree: &XmlTree, root: NodeId, mf: &MasterFiles) -> GeneralLedger {
    let Some(gle) = tree.child(root, "GeneralLedgerEntries") else {
        return GeneralLedger::default();
    };
    let mut gl = GeneralLedger {
        node: Some(gle),
        declared_entries: tree.child_i64(gle, "NumberOfEntries"),
        declared_debit: round2(tree.child_f64(gle, "TotalDebit")),
        declared_credit: round2(tree.child_f64(gle, "TotalCredit")),
        ..Default::default()
    };

    let (mut calc_d, mut calc_c) = (0.0, 0.0);
    for j in tree.children_named(gle, "Journal") {
        let j_id = tree.child_text(j, "JournalID");
        let j_desc = tree.child_text(j, "Description");
        let (mut j_tx, mut j_ln, mut j_d, mut j_c) = (0usize, 0usize, 0.0, 0.0);

        for tx in tree.children_named(j, "Transaction") {
            j_tx += 1;
            let tx_idx = gl.transactions.len();
            let tx_id = tree.child_text(tx, "TransactionID");
            let tx_date = tree.child_text(tx, "TransactionDate");
            let gl_date = tree.child_text(tx, "GLPostingDate");
            let tx_desc = tree.child_text(tx, "Description");

            let (mut tx_d, mut tx_c) = (0.0, 0.0);
            let mut line_indices = Vec::new();

            for ln in tree.children_named(tx, "TransactionLine") {
                j_ln += 1;
                let (d_amt, d_cur) = parse_amount(tree, tree.child(ln, "DebitAmount"));
                let (c_amt, c_cur) = parse_amount(tree, tree.child(ln, "CreditAmount"));
                let tax_el = tree.child(ln, "TaxInformation");
                let cust_id = tree.child_text(ln, "CustomerID");
                let sup_id = tree.child_text(ln, "SupplierID");

                let (partner_id, partner_name) = if !cust_id.is_empty() && cust_id != "0" {
                    let name = mf
                        .customer_map
                        .get(&cust_id)
                        .map(|&i| mf.customers[i].name.clone())
                        .unwrap_or_default();
                    (cust_id, name)
                } else if !sup_id.is_empty() && sup_id != "0" {
                    let name = mf
                        .supplier_map
                        .get(&sup_id)
                        .map(|&i| mf.suppliers[i].name.clone())
                        .unwrap_or_default();
                    (sup_id, name)
                } else {
                    (String::new(), String::new())
                };

                let cur = if !d_cur.is_empty() {
                    d_cur
                } else if !c_cur.is_empty() {
                    c_cur
                } else {
                    "RON".into()
                };
                let li = gl.lines.len();
                line_indices.push(li);
                gl.lines.push(GlLine {
                    node: ln,
                    tx_idx,
                    record_id: tree.child_text(ln, "RecordID"),
                    journal_id: j_id.clone(),
                    transaction_id: tx_id.clone(),
                    transaction_date: tx_date.clone(),
                    account_id: tree.child_text(ln, "AccountID"),
                    partner_id,
                    partner_name,
                    description: tree.child_text(ln, "Description"),
                    debit: d_amt,
                    credit: c_amt,
                    currency: cur,
                    tax_code: tree.child_opt_text(tax_el, "TaxCode"),
                });
                tx_d += d_amt;
                tx_c += c_amt;
            }
            tx_d = round2(tx_d);
            tx_c = round2(tx_c);
            let diff = round2(tx_d - tx_c);
            j_d += tx_d;
            j_c += tx_c;
            calc_d += tx_d;
            calc_c += tx_c;
            gl.transactions.push(Transaction {
                node: tx,
                id: tx_id,
                journal_id: j_id.clone(),
                journal_desc: j_desc.clone(),
                date: tx_date,
                gl_date,
                description: tx_desc,
                line_indices,
                total_debit: tx_d,
                total_credit: tx_c,
                diff,
                is_balanced: diff.abs() < 0.01,
            });
        }
        gl.journals.push(Journal {
            id: j_id,
            description: j_desc,
            tx_count: j_tx,
            line_count: j_ln,
            total_debit: round2(j_d),
            total_credit: round2(j_c),
            diff: round2(j_d - j_c),
        });
    }
    gl.calc_debit = round2(calc_d);
    gl.calc_credit = round2(calc_c);
    gl
}

fn parse_invoices(
    tree: &XmlTree,
    container: Option<NodeId>,
    is_sales: bool,
    mf: &MasterFiles,
) -> InvoiceGroup {
    let mut grp = InvoiceGroup::default();
    let Some(c) = container else { return grp };
    let info_tag = if is_sales {
        "CustomerInfo"
    } else {
        "SupplierInfo"
    };
    let id_tag = if is_sales { "CustomerID" } else { "SupplierID" };

    for inv in tree.children_named(c, "Invoice") {
        let info_el = tree.child(inv, info_tag);
        let partner_id = tree.child_opt_text(info_el, id_tag);
        let partner_name = if is_sales {
            mf.customer_map
                .get(&partner_id)
                .map(|&i| mf.customers[i].name.clone())
        } else {
            mf.supplier_map
                .get(&partner_id)
                .map(|&i| mf.suppliers[i].name.clone())
        }
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if partner_id.is_empty() {
                "—".into()
            } else {
                partner_id.clone()
            }
        });

        let mut cur = "RON".to_string();
        let mut lines = Vec::new();
        for ln in tree.children_named(inv, "InvoiceLine") {
            let (amt, lc) = parse_amount(tree, tree.child(ln, "InvoiceLineAmount"));
            let tax_el = tree.child(ln, "TaxInformation");
            let (tax_amt, _) = parse_amount(tree, tax_el.and_then(|t| tree.child(t, "TaxAmount")));
            let dc = tree.child_text(ln, "DebitCreditIndicator");
            if !lc.is_empty() {
                cur = lc.clone();
            }
            lines.push(InvoiceLine {
                node: ln,
                line_number: tree.child_text(ln, "LineNumber"),
                account_id: tree.child_text(ln, "AccountID"),
                description: tree.child_text(ln, "Description"),
                quantity: tree.child_f64(ln, "Quantity"),
                unit_price: tree.child_f64(ln, "UnitPrice"),
                amount: amt,
                signed_amount: amt,
                currency: if lc.is_empty() { cur.clone() } else { lc },
                dc,
                tax_code: tree.child_opt_text(tax_el, "TaxCode"),
                tax_amount: tax_amt,
                signed_tax: tax_amt,
            });
        }
        grp.invoices.push(Invoice {
            node: inv,
            info_node: info_el,
            is_sales,
            invoice_no: tree.child_text(inv, "InvoiceNo"),
            date: tree.child_text(inv, "InvoiceDate"),
            inv_type: tree.child_text(inv, "InvoiceType"),
            account_id: tree.child_text(inv, "AccountID"),
            partner_id,
            partner_name,
            currency: cur,
            net: 0.0,
            tax: 0.0,
            gross: 0.0,
            lines,
        });
    }
    recalc_invoice_group(&mut grp, is_sales);
    grp
}

fn parse_payments(tree: &XmlTree, container: Option<NodeId>, mf: &MasterFiles) -> PaymentGroup {
    let mut grp = PaymentGroup::default();
    let Some(c) = container else { return grp };
    for pay in tree.children_named(c, "Payment") {
        let mut cur = "RON".to_string();
        let mut partner_id = String::new();
        let mut partner_name = String::new();
        let mut lines = Vec::new();
        for ln in tree.children_named(pay, "PaymentLine") {
            let (amt, lc) = parse_amount(tree, tree.child(ln, "PaymentLineAmount"));
            let dc = tree.child_text(ln, "DebitCreditIndicator");
            let cust_id = tree.child_text(ln, "CustomerID");
            let sup_id = tree.child_text(ln, "SupplierID");
            if !lc.is_empty() {
                cur = lc.clone();
            }
            let (pid, pname) = if !cust_id.is_empty() && cust_id != "0" {
                let n = mf
                    .customer_map
                    .get(&cust_id)
                    .map(|&i| mf.customers[i].name.clone())
                    .unwrap_or_default();
                (cust_id, n)
            } else if !sup_id.is_empty() && sup_id != "0" {
                let n = mf
                    .supplier_map
                    .get(&sup_id)
                    .map(|&i| mf.suppliers[i].name.clone())
                    .unwrap_or_default();
                (sup_id, n)
            } else {
                (String::new(), String::new())
            };
            if partner_id.is_empty() && !pid.is_empty() {
                partner_id = pid.clone();
            }
            if partner_name.is_empty() && !pname.is_empty() {
                partner_name = pname.clone();
            }
            lines.push(PaymentLine {
                node: ln,
                line_number: tree.child_text(ln, "LineNumber"),
                account_id: tree.child_text(ln, "AccountID"),
                partner_id: pid,
                partner_name: pname,
                dc,
                amount: amt,
                currency: if lc.is_empty() { cur.clone() } else { lc },
            });
        }
        if partner_name.is_empty() {
            partner_name = if partner_id.is_empty() {
                "—".into()
            } else {
                partner_id.clone()
            };
        }
        grp.payments.push(Payment {
            node: pay,
            ref_no: tree.child_text(pay, "PaymentRefNo"),
            date: tree.child_text(pay, "TransactionDate"),
            method: tree.child_text(pay, "PaymentMethod"),
            description: tree.child_text(pay, "Description"),
            partner_id,
            partner_name,
            currency: cur,
            debit: 0.0,
            credit: 0.0,
            lines,
        });
    }
    recalc_payment_group(&mut grp);
    grp
}

fn parse_movements(tree: &XmlTree, container: Option<NodeId>) -> MovementGroup {
    let mut grp = MovementGroup::default();
    let Some(c) = container else { return grp };
    for sm in tree.children_named(c, "StockMovement") {
        let lines = tree.children_named(sm, "Line");
        let (mut qty, mut val) = (0.0, 0.0);
        for ln in &lines {
            qty += tree.child_f64(*ln, "Quantity");
            val += tree.child_f64(*ln, "BookValue");
        }
        grp.movements.push(StockMovement {
            reference: tree.child_text(sm, "MovementReference"),
            date: tree.child_text(sm, "MovementDate"),
            movement_type: tree.child_text(sm, "MovementType"),
            line_count: lines.len(),
            total_qty: round2(qty),
            total_value: round2(val),
        });
    }
    grp
}

fn parse_asset_transactions(tree: &XmlTree, container: Option<NodeId>) -> AssetTxGroup {
    let mut grp = AssetTxGroup::default();
    let Some(c) = container else { return grp };
    for at in tree.children_named(c, "AssetTransaction") {
        let val = tree
            .child(at, "AssetTransactionValuations")
            .and_then(|v| tree.child(v, "AssetTransactionValuation"));
        grp.transactions.push(AssetTransaction {
            tx_id: tree.child_text(at, "AssetTransactionID"),
            asset_id: tree.child_text(at, "AssetID"),
            tx_date: tree.child_text(at, "AssetTransactionDate"),
            tx_type: tree.child_text(at, "AssetTransactionType"),
            description: tree.child_text(at, "Description"),
            tx_amount: tree.child_opt_f64(val, "AssetTransactionAmount"),
        });
    }
    grp
}

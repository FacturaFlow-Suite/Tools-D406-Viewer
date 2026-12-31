pub mod audit;
pub mod model;
pub mod parser;
pub mod xmlnode;

pub use audit::is_valid_account_id;
pub use model::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nomenclatures::Store;

    const SAMPLE_SAFT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<nsSAFT:AuditFile xmlns:nsSAFT="mfp:anaf:dgti:d406:declaratie:v1">
  <nsSAFT:Header>
    <nsSAFT:AuditFileVersion>2.0</nsSAFT:AuditFileVersion>
    <nsSAFT:AuditFileCountry>RO</nsSAFT:AuditFileCountry>
    <nsSAFT:AuditFileRegion>RO-B</nsSAFT:AuditFileRegion>
    <nsSAFT:AuditFileDateCreated>2026-11-30</nsSAFT:AuditFileDateCreated>
    <nsSAFT:Company>
      <nsSAFT:RegistrationNumber>RO12345678</nsSAFT:RegistrationNumber>
      <nsSAFT:Name>Test SRL</nsSAFT:Name>
      <nsSAFT:Address>
        <nsSAFT:StreetName>Str. Test</nsSAFT:StreetName>
        <nsSAFT:City>Bucuresti</nsSAFT:City>
        <nsSAFT:Country>RO</nsSAFT:Country>
      </nsSAFT:Address>
    </nsSAFT:Company>
    <nsSAFT:DefaultCurrencyCode>RON</nsSAFT:DefaultCurrencyCode>
    <nsSAFT:SelectionCriteria>
      <nsSAFT:SelectionStartDate>2026-11-01</nsSAFT:SelectionStartDate>
      <nsSAFT:SelectionEndDate>2026-11-30</nsSAFT:SelectionEndDate>
    </nsSAFT:SelectionCriteria>
    <nsSAFT:HeaderComment>L</nsSAFT:HeaderComment>
    <nsSAFT:TaxAccountingBasis>A</nsSAFT:TaxAccountingBasis>
  </nsSAFT:Header>
  <nsSAFT:MasterFiles>
    <nsSAFT:GeneralLedgerAccounts>
      <nsSAFT:Account>
        <nsSAFT:AccountID>4111</nsSAFT:AccountID>
        <nsSAFT:AccountDescription>Clienti</nsSAFT:AccountDescription>
        <nsSAFT:AccountType>Activ</nsSAFT:AccountType>
        <nsSAFT:OpeningDebitBalance>100.00</nsSAFT:OpeningDebitBalance>
        <nsSAFT:OpeningCreditBalance>0.00</nsSAFT:OpeningCreditBalance>
        <nsSAFT:ClosingDebitBalance>219.00</nsSAFT:ClosingDebitBalance>
        <nsSAFT:ClosingCreditBalance>0.00</nsSAFT:ClosingCreditBalance>
      </nsSAFT:Account>
      <nsSAFT:Account>
        <nsSAFT:AccountID>707</nsSAFT:AccountID>
        <nsSAFT:AccountDescription>Venituri din vanzarea marfurilor</nsSAFT:AccountDescription>
        <nsSAFT:AccountType>Pasiv</nsSAFT:AccountType>
        <nsSAFT:OpeningDebitBalance>0.00</nsSAFT:OpeningDebitBalance>
        <nsSAFT:OpeningCreditBalance>100.00</nsSAFT:OpeningCreditBalance>
        <nsSAFT:ClosingDebitBalance>0.00</nsSAFT:ClosingDebitBalance>
        <nsSAFT:ClosingCreditBalance>219.00</nsSAFT:ClosingCreditBalance>
      </nsSAFT:Account>
    </nsSAFT:GeneralLedgerAccounts>
    <nsSAFT:TaxTable>
      <nsSAFT:TaxTableEntry>
        <nsSAFT:TaxType>300</nsSAFT:TaxType>
        <nsSAFT:Description>TVA</nsSAFT:Description>
        <nsSAFT:TaxCodeDetails>
          <nsSAFT:TaxCode>310301</nsSAFT:TaxCode>
          <nsSAFT:Description>Livrari scutite</nsSAFT:Description>
          <nsSAFT:TaxPercentage>0.00</nsSAFT:TaxPercentage>
          <nsSAFT:BaseRate>1.0000</nsSAFT:BaseRate>
          <nsSAFT:Country>RO</nsSAFT:Country>
        </nsSAFT:TaxCodeDetails>
      </nsSAFT:TaxTableEntry>
    </nsSAFT:TaxTable>
    <nsSAFT:MovementTypeTable>
      <nsSAFT:MovementTypeTableEntry>
        <nsSAFT:MovementType>10</nsSAFT:MovementType>
        <nsSAFT:Description>Achizitie</nsSAFT:Description>
      </nsSAFT:MovementTypeTableEntry>
    </nsSAFT:MovementTypeTable>
  </nsSAFT:MasterFiles>
  <nsSAFT:GeneralLedgerEntries>
    <nsSAFT:NumberOfEntries>1</nsSAFT:NumberOfEntries>
    <nsSAFT:TotalDebit>119.00</nsSAFT:TotalDebit>
    <nsSAFT:TotalCredit>119.00</nsSAFT:TotalCredit>
    <nsSAFT:Journal>
      <nsSAFT:JournalID>V</nsSAFT:JournalID>
      <nsSAFT:Description>Vanzari</nsSAFT:Description>
      <nsSAFT:Transaction>
        <nsSAFT:TransactionID>TX-1</nsSAFT:TransactionID>
        <nsSAFT:TransactionDate>2026-11-15</nsSAFT:TransactionDate>
        <nsSAFT:Description>Factura 1</nsSAFT:Description>
        <nsSAFT:TransactionLine>
          <nsSAFT:RecordID>1</nsSAFT:RecordID>
          <nsSAFT:AccountID>4111</nsSAFT:AccountID>
          <nsSAFT:DebitAmount>
            <nsSAFT:Amount>119.00</nsSAFT:Amount>
            <nsSAFT:CurrencyCode>RON</nsSAFT:CurrencyCode>
          </nsSAFT:DebitAmount>
        </nsSAFT:TransactionLine>
        <nsSAFT:TransactionLine>
          <nsSAFT:RecordID>2</nsSAFT:RecordID>
          <nsSAFT:AccountID>707</nsSAFT:AccountID>
          <nsSAFT:CreditAmount>
            <nsSAFT:Amount>119.00</nsSAFT:Amount>
            <nsSAFT:CurrencyCode>RON</nsSAFT:CurrencyCode>
          </nsSAFT:CreditAmount>
        </nsSAFT:TransactionLine>
      </nsSAFT:Transaction>
    </nsSAFT:Journal>
  </nsSAFT:GeneralLedgerEntries>
  <nsSAFT:SourceDocuments>
    <nsSAFT:SalesInvoices>
      <nsSAFT:NumberOfEntries>1</nsSAFT:NumberOfEntries>
      <nsSAFT:Invoice>
        <nsSAFT:InvoiceNo>FV-001</nsSAFT:InvoiceNo>
        <nsSAFT:CustomerInfo>
          <nsSAFT:CustomerID>RO999</nsSAFT:CustomerID>
        </nsSAFT:CustomerInfo>
        <nsSAFT:AccountID>4111</nsSAFT:AccountID>
        <nsSAFT:InvoiceDate>2026-11-15</nsSAFT:InvoiceDate>
        <nsSAFT:InvoiceType>380</nsSAFT:InvoiceType>
        <nsSAFT:InvoiceLine>
          <nsSAFT:LineNumber>1</nsSAFT:LineNumber>
          <nsSAFT:AccountID>707</nsSAFT:AccountID>
          <nsSAFT:Description>Marfa</nsSAFT:Description>
          <nsSAFT:InvoiceLineAmount>
            <nsSAFT:Amount>100.00</nsSAFT:Amount>
            <nsSAFT:CurrencyCode>RON</nsSAFT:CurrencyCode>
          </nsSAFT:InvoiceLineAmount>
          <nsSAFT:DebitCreditIndicator>C</nsSAFT:DebitCreditIndicator>
        </nsSAFT:InvoiceLine>
      </nsSAFT:Invoice>
    </nsSAFT:SalesInvoices>
  </nsSAFT:SourceDocuments>
</nsSAFT:AuditFile>"#;

    #[test]
    fn test_parse_edit_undo_and_serialize() {
        let noms = Store::global();
        let mut doc = Document::parse_bytes(SAMPLE_SAFT.as_bytes(), "test.xml", noms).unwrap();
        assert_eq!(doc.audit.issue_count, 0);
        assert_eq!(doc.master_files.movement_types.len(), 1);

        let old = doc.header.company.name.clone();
        doc.update_header_field("company.name", "FacturaFlow SRL", noms);
        doc.record_change(
            "Antet",
            "Header",
            "Name",
            old.clone(),
            "FacturaFlow SRL".into(),
            UndoAction::Header {
                field: "company.name".into(),
                value: old,
            },
        );
        let serialized = String::from_utf8(doc.tree.serialize()).unwrap();
        assert!(serialized.contains("<nsSAFT:Name>FacturaFlow SRL</nsSAFT:Name>"));

        doc.undo_all(noms);
        assert_eq!(doc.header.company.name, "Test SRL");
    }

    #[test]
    fn test_edge_cases_and_sync_totals() {
        let noms = Store::global();
        assert!(Document::parse_bytes(b"<Root/>", "bad.xml", noms).is_err());

        let min = Document::parse_bytes(
            b"<AuditFile><Header><HeaderComment>INVALID</HeaderComment></Header></AuditFile>",
            "min.xml",
            noms,
        )
        .unwrap();
        assert!(min.audit.issue_count > 0);

        let mut doc = Document::parse_bytes(SAMPLE_SAFT.as_bytes(), "test.xml", noms).unwrap();
        doc.update_gl_line_field(0, "debit", "200.00", noms);
        doc.update_gl_line_field(1, "credit", "200.00", noms);
        let (_, _, nd, nc) = doc.sync_gl_totals(noms);
        assert_eq!((nd, nc), (200.0, 200.0));
    }
}

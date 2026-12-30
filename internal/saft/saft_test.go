package saft

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"FacturaFlow-Tools/D406-Viewer/internal/nomenclatures"
)

const sampleSAFT = `<?xml version="1.0" encoding="UTF-8"?>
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
</nsSAFT:AuditFile>`

func TestParseEditUndoAndSave(t *testing.T) {
	noms, err := nomenclatures.Default()
	if err != nil {
		t.Fatalf("nomenclatures load: %v", err)
	}

	doc, err := ParseBytes([]byte(sampleSAFT), "test.xml", noms)
	if err != nil {
		t.Fatalf("ParseBytes failed: %v", err)
	}

	if doc.Audit.IssueCount != 0 {
		for _, c := range doc.Audit.Checks {
			if c.Status != "ok" {
				t.Errorf("unexpected audit issue: [%s] %s — %s", c.Status, c.Title, c.Desc)
			}
		}
	}

	if len(doc.MasterFiles.MovementTypes) != 1 || doc.MasterFiles.MovementTypes[0].MovementType != "10" {
		t.Fatalf("expected MovementType 10 parsed")
	}

	// Edit company name & verify namespace preserved on serialize
	oldName := doc.Header.Company.Name
	doc.UpdateHeaderField("company.name", "FacturaFlow SRL", noms)
	doc.RecordChange("Antet", "Header", "Name", oldName, "FacturaFlow SRL", func() {
		doc.UpdateHeaderField("company.name", oldName, noms)
	})

	outPath := filepath.Join(t.TempDir(), "saved.xml")
	if err := doc.SaveToFile(outPath); err != nil {
		t.Fatalf("SaveToFile failed: %v", err)
	}
	savedBytes, err := os.ReadFile(outPath)
	if err != nil {
		t.Fatalf("ReadFile failed: %v", err)
	}
	savedStr := string(savedBytes)
	if !strings.Contains(savedStr, `<nsSAFT:Name>FacturaFlow SRL</nsSAFT:Name>`) {
		t.Fatalf("expected namespace-preserved updated Name in saved XML:\n%s", savedStr)
	}

	// Undo
	doc.UndoAll(noms)
	if doc.Header.Company.Name != "Test SRL" {
		t.Fatalf("expected UndoAll to restore 'Test SRL', got %q", doc.Header.Company.Name)
	}
}

func TestEdgeCasesAndAuditDetection(t *testing.T) {
	noms, err := nomenclatures.Default()
	if err != nil {
		t.Fatalf("nomenclatures load: %v", err)
	}

	// Non-AuditFile root should error cleanly
	if _, err := ParseBytes([]byte(`<Root><Child/></Root>`), "bad.xml", noms); err == nil {
		t.Fatal("expected error for non-AuditFile XML")
	}

	// Minimal AuditFile with empty sections should not panic
	minimal := `<AuditFile><Header><HeaderComment>INVALID</HeaderComment></Header></AuditFile>`
	doc, err := ParseBytes([]byte(minimal), "minimal.xml", noms)
	if err != nil {
		t.Fatalf("unexpected error on minimal AuditFile: %v", err)
	}
	if doc.Audit.IssueCount == 0 {
		t.Fatal("expected audit warning for invalid HeaderComment")
	}

	// SyncGLTotals should synchronize declared totals after line edit
	doc2, err := ParseBytes([]byte(sampleSAFT), "test.xml", noms)
	if err != nil {
		t.Fatalf("ParseBytes failed: %v", err)
	}
	doc2.UpdateGLLineField(doc2.GeneralLedger.Lines[0], "debit", "200.00", noms)
	doc2.UpdateGLLineField(doc2.GeneralLedger.Lines[1], "credit", "200.00", noms)
	_, _, newD, newC := doc2.SyncGLTotals(noms)
	if newD != 200 || newC != 200 {
		t.Fatalf("expected SyncGLTotals 200/200, got %.2f/%.2f", newD, newC)
	}

	// AtomicWriteFile preserves existing file permissions
	p := filepath.Join(t.TempDir(), "perm.xml")
	if err := os.WriteFile(p, []byte("old"), 0640); err != nil {
		t.Fatal(err)
	}
	if err := doc2.SaveToFile(p); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(p)
	if err != nil {
		t.Fatal(err)
	}
	if info.Mode().Perm() != 0640 {
		t.Fatalf("expected permissions 0640 preserved, got %o", info.Mode().Perm())
	}
}

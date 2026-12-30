package saft

import (
	"fmt"
	"math"
	"regexp"
	"strings"

	"FacturaFlow-Tools/D406-Viewer/internal/nomenclatures"
)

var digitsOnlyRe = regexp.MustCompile(`^\d+$`)

func IsValidAccountID(doc *Document, accID string) bool {
	if accID == "" || !digitsOnlyRe.MatchString(accID) {
		return false
	}
	_, ok := doc.MasterFiles.AccountMap[accID]
	return ok
}

// RunAudit executes internal consistency checks AND official ANAF nomenclature validations
// powered by RO_SAFT_SchemaDefCod_16.02.2026.xlsx.
func RunAudit(doc *Document, noms *nomenclatures.Store) AuditReport {
	var checks []AuditCheck
	gl := &doc.GeneralLedger
	cur := doc.Header.Currency
	if cur == "" {
		cur = "RON"
	}

	// 1. Missing or invalid AccountIDs in GL & Invoices
	var badGL []*GLLine
	for _, l := range gl.Lines {
		if !IsValidAccountID(doc, l.AccountID) {
			badGL = append(badGL, l)
		}
	}
	if len(badGL) > 0 {
		samples := make([]string, 0, 4)
		for i := 0; i < len(badGL) && i < 4; i++ {
			a := badGL[i].AccountID
			if a == "" {
				a = "LIPSĂ"
			}
			samples = append(samples, fmt.Sprintf("%s (cont: %q)", badGL[i].TransactionID, a))
		}
		checks = append(checks, AuditCheck{
			Status:     "error",
			Title:      fmt.Sprintf("%d linii contabile au AccountID invalid sau lipsă", len(badGL)),
			Desc:       "Exemple: " + strings.Join(samples, ", "),
			ActionText: "Deschide Linii Contabile",
			ActionView: "gl-lines",
			FilterKey:  "account",
			FilterVal:  badGL[0].AccountID,
		})
	}

	badSales := 0
	badPurch := 0
	var badInvSample []string
	firstBadInvNo := ""
	for _, inv := range doc.SourceDocuments.SalesInvoices.Invoices {
		for _, l := range inv.Lines {
			if !IsValidAccountID(doc, l.AccountID) {
				badSales++
				if firstBadInvNo == "" {
					firstBadInvNo = inv.InvoiceNo
				}
				if len(badInvSample) < 4 {
					badInvSample = append(badInvSample, fmt.Sprintf("%s (linia %s)", inv.InvoiceNo, l.LineNumber))
				}
			}
		}
	}
	for _, inv := range doc.SourceDocuments.PurchaseInvoices.Invoices {
		for _, l := range inv.Lines {
			if !IsValidAccountID(doc, l.AccountID) {
				badPurch++
				if firstBadInvNo == "" {
					firstBadInvNo = inv.InvoiceNo
				}
				if len(badInvSample) < 4 {
					badInvSample = append(badInvSample, fmt.Sprintf("%s (linia %s)", inv.InvoiceNo, l.LineNumber))
				}
			}
		}
	}
	if badSales+badPurch > 0 {
		view := "sales"
		if badSales == 0 {
			view = "purchases"
		}
		checks = append(checks, AuditCheck{
			Status:     "error",
			Title:      fmt.Sprintf("%d linii de factură au AccountID invalid sau lipsă", badSales+badPurch),
			Desc:       "Facturi afectate: " + strings.Join(badInvSample, ", "),
			ActionText: "Deschide Facturi",
			ActionView: view,
			FilterKey:  "q",
			FilterVal:  firstBadInvNo,
		})
	}

	// 2. GL Declared Debit vs Credit
	glDeclDiff := Round2(gl.DeclaredDebit - gl.DeclaredCredit)
	if math.Abs(glDeclDiff) < 0.01 {
		checks = append(checks, AuditCheck{
			Status: "ok",
			Title:  "Echilibru Registru Jurnal (Totaluri Declarate)",
			Desc:   fmt.Sprintf("Total Debit (%.2f) = Total Credit (%.2f) %s.", gl.DeclaredDebit, gl.DeclaredCredit, cur),
		})
	} else {
		checks = append(checks, AuditCheck{
			Status:     "error",
			Title:      "Dezechilibru în Totalurile Declarate ale Registrului Jurnal",
			Desc:       fmt.Sprintf("Total Debit (%.2f) ≠ Total Credit (%.2f). Diferență: %.2f %s.", gl.DeclaredDebit, gl.DeclaredCredit, glDeclDiff, cur),
			ActionText: "Vezi tranzacții neechilibrate",
			ActionView: "gl-transactions",
			FilterKey:  "unbalanced",
			FilterVal:  "true",
		})
	}

	// 3. Unbalanced GL transactions
	unbalCount := 0
	for _, tx := range gl.Transactions {
		if !tx.IsBalanced {
			unbalCount++
		}
	}
	if unbalCount == 0 {
		checks = append(checks, AuditCheck{
			Status: "ok",
			Title:  "Toate notele contabile sunt echilibrate",
			Desc:   fmt.Sprintf("Toate cele %d tranzacții din Registru Jurnal au Debit = Credit.", len(gl.Transactions)),
		})
	} else {
		checks = append(checks, AuditCheck{
			Status:     "error",
			Title:      fmt.Sprintf("%d tranzacții neechilibrate în Registru Jurnal", unbalCount),
			Desc:       "Există note contabile unde suma pe Debit diferă de suma pe Credit.",
			ActionText: "Filtrează neechilibrate",
			ActionView: "gl-transactions",
			FilterKey:  "unbalanced",
			FilterVal:  "true",
		})
	}

	// 4. GL Declared vs Calculated lines
	glCalcDiffD := Round2(gl.DeclaredDebit - gl.CalcDebit)
	glCalcDiffC := Round2(gl.DeclaredCredit - gl.CalcCredit)
	if math.Abs(glCalcDiffD) < 0.01 && math.Abs(glCalcDiffC) < 0.01 {
		checks = append(checks, AuditCheck{
			Status: "ok",
			Title:  "Concordanță Totaluri Header vs Linii Registru Jurnal",
			Desc:   fmt.Sprintf("Sumele calculate din cele %d linii corespund exact cu antetul GeneralLedgerEntries.", len(gl.Lines)),
		})
	} else {
		checks = append(checks, AuditCheck{
			Status: "warn",
			Title:  "Diferență între Totalurile Declarate și Suma Liniilor GL",
			Desc:   fmt.Sprintf("Dif. Debit: %.2f | Dif. Credit: %.2f %s.", glCalcDiffD, glCalcDiffC, cur),
		})
	}

	// 5. Duplicate AccountIDs in MasterFiles
	accCounts := make(map[string]int, len(doc.MasterFiles.Accounts))
	for _, a := range doc.MasterFiles.Accounts {
		accCounts[a.ID]++
	}
	var dupAccs []string
	for id, c := range accCounts {
		if c > 1 {
			dupAccs = append(dupAccs, fmt.Sprintf("%s (×%d)", id, c))
		}
	}
	if len(dupAccs) > 0 {
		sample := dupAccs
		if len(sample) > 8 {
			sample = sample[:8]
		}
		checks = append(checks, AuditCheck{
			Status:     "warn",
			Title:      fmt.Sprintf("%d coduri de cont apar duplicat în Planul de Conturi", len(dupAccs)),
			Desc:       "Exemple: " + strings.Join(sample, ", "),
			ActionText: "Deschide Planul de Conturi",
			ActionView: "accounts",
		})
	} else {
		checks = append(checks, AuditCheck{
			Status: "ok",
			Title:  "Plan de Conturi fără coduri duplicate",
			Desc:   fmt.Sprintf("Toate cele %d conturi au AccountID unic.", len(doc.MasterFiles.Accounts)),
		})
	}

	// 6. Trial Balance Opening/Closing check
	var openD, openC, closeD, closeC float64
	for _, a := range doc.MasterFiles.Accounts {
		openD += a.OpenDebit
		openC += a.OpenCredit
		closeD += a.CloseDebit
		closeC += a.CloseCredit
	}
	openD, openC = Round2(openD), Round2(openC)
	closeD, closeC = Round2(closeD), Round2(closeC)
	diffOpen := Round2(openD - openC)
	diffClose := Round2(closeD - closeC)
	if math.Abs(diffOpen) < 0.01 && math.Abs(diffClose) < 0.01 {
		checks = append(checks, AuditCheck{
			Status: "ok",
			Title:  "Balanță de Verificare (Solduri Inițiale și Finale) Echilibrată",
			Desc:   fmt.Sprintf("Sold Inițial: %.2f | Sold Final: %.2f %s.", openD, closeD, cur),
		})
	} else {
		checks = append(checks, AuditCheck{
			Status:     "warn",
			Title:      "Diferență în Balanța de Verificare (Plan de Conturi)",
			Desc:       fmt.Sprintf("Dif. Sold Inițial (D-C): %.2f | Dif. Sold Final (D-C): %.2f %s.", diffOpen, diffClose, cur),
			ActionText: "Verifică Planul de Conturi",
			ActionView: "accounts",
		})
	}

	// 7. Official ANAF Nomenclature Validations (from RO_SAFT_SchemaDefCod_16.02.2026.xlsx)
	if noms != nil {
		// 7a. HeaderComment & TaxAccountingBasis & Currency & Country
		var headerIssues []string
		if doc.Header.HeaderComment != "" {
			if _, ok := noms.LookupHeaderComment(doc.Header.HeaderComment); !ok {
				headerIssues = append(headerIssues, fmt.Sprintf("HeaderComment=%q invalid (așteptat L/T/A/C/NL/NT)", doc.Header.HeaderComment))
			}
		}
		if doc.Header.TaxAccountingBasis != "" {
			if _, ok := noms.LookupTaxBasis(doc.Header.TaxAccountingBasis); !ok {
				headerIssues = append(headerIssues, fmt.Sprintf("TaxAccountingBasis=%q invalid", doc.Header.TaxAccountingBasis))
			}
		}
		if doc.Header.Currency != "" {
			if _, ok := noms.LookupCurrency(doc.Header.Currency); !ok {
				headerIssues = append(headerIssues, fmt.Sprintf("DefaultCurrencyCode=%q invalid ISO 4217", doc.Header.Currency))
			}
		}
		if doc.Header.Country != "" {
			if _, ok := noms.LookupCountry(doc.Header.Country); !ok {
				headerIssues = append(headerIssues, fmt.Sprintf("AuditFileCountry=%q invalid ISO 3166", doc.Header.Country))
			}
		}
		if len(headerIssues) > 0 {
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      fmt.Sprintf("%d coduri din Antet nu corespund nomenclatoarelor ANAF", len(headerIssues)),
				Desc:       strings.Join(headerIssues, "; "),
				ActionText: "Deschide Antet",
				ActionView: "header",
			})
		} else {
			checks = append(checks, AuditCheck{
				Status: "ok",
				Title:  "Coduri Antet conforme cu Nomenclatoarele ANAF (16.02.2026)",
				Desc:   fmt.Sprintf("HeaderComment=%s, TaxAccountingBasis=%s, Monedă=%s, Țară=%s.", doc.Header.HeaderComment, doc.Header.TaxAccountingBasis, doc.Header.Currency, doc.Header.Country),
			})
		}

		// 7b. TaxCode validation (VAT / WHT) in TaxTable
		var badTaxCodes []string
		var inactiveTaxCodes []string
		for _, t := range doc.MasterFiles.Taxes {
			if t.TaxCode == "" {
				continue
			}
			_, inactive, ok := noms.LookupTaxCode(t.TaxCode)
			if !ok {
				badTaxCodes = append(badTaxCodes, t.TaxCode)
			} else if inactive {
				inactiveTaxCodes = append(inactiveTaxCodes, t.TaxCode)
			}
		}
		if len(badTaxCodes) > 0 {
			sample := badTaxCodes
			if len(sample) > 6 {
				sample = sample[:6]
			}
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      fmt.Sprintf("%d coduri din TaxTable nu se regăsesc în nomenclatorul ANAF TVA/WHT", len(badTaxCodes)),
				Desc:       "Exemple: " + strings.Join(sample, ", "),
				ActionText: "Deschide Taxe & UM",
				ActionView: "taxes",
			})
		}
		if len(inactiveTaxCodes) > 0 {
			sample := inactiveTaxCodes
			if len(sample) > 6 {
				sample = sample[:6]
			}
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      fmt.Sprintf("%d coduri TVA din TaxTable sunt marcate INACTIVE în schema 2026", len(inactiveTaxCodes)),
				Desc:       "Exemple: " + strings.Join(sample, ", "),
				ActionText: "Deschide Taxe & UM",
				ActionView: "taxes",
			})
		}

		// 7c. InvoiceType validation
		badInvTypes := make(map[string]int)
		for _, inv := range doc.SourceDocuments.SalesInvoices.Invoices {
			if inv.Type != "" {
				if _, ok := noms.LookupInvoiceType(inv.Type); !ok {
					badInvTypes[inv.Type]++
				}
			}
		}
		for _, inv := range doc.SourceDocuments.PurchaseInvoices.Invoices {
			if inv.Type != "" {
				if _, ok := noms.LookupInvoiceType(inv.Type); !ok {
					badInvTypes[inv.Type]++
				}
			}
		}
		if len(badInvTypes) > 0 {
			var parts []string
			for k, cnt := range badInvTypes {
				parts = append(parts, fmt.Sprintf("%s (×%d)", k, cnt))
			}
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      "Tipuri de factură (InvoiceType) nerecunoscute în Nom_Tipuri_facturi",
				Desc:       strings.Join(parts, ", "),
				ActionText: "Deschide Nomenclatoare",
				ActionView: "nomenclatures",
			})
		}

		// 7d. UOM validation
		var badUOM []string
		for _, u := range doc.MasterFiles.UOMs {
			if u.Code != "" {
				if _, ok := noms.LookupUOM(u.Code); !ok {
					badUOM = append(badUOM, u.Code)
				}
			}
		}
		if len(badUOM) > 0 {
			sample := badUOM
			if len(sample) > 6 {
				sample = sample[:6]
			}
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      fmt.Sprintf("%d unități de măsură din UOMTable nu există în nomenclatorul ANAF", len(badUOM)),
				Desc:       "Exemple: " + strings.Join(sample, ", "),
				ActionText: "Deschide Taxe & UM",
				ActionView: "taxes",
			})
		}

		// 7e. NC8 Commodity Code validation in Products
		var badNC8 []string
		for _, p := range doc.MasterFiles.Products {
			if p.CommodityCode != "" && p.CommodityCode != "0" && p.CommodityCode != "00000000" {
				if _, ok := noms.LookupNC8(p.CommodityCode); !ok {
					badNC8 = append(badNC8, fmt.Sprintf("%s (%s)", p.Code, p.CommodityCode))
				}
			}
		}
		if len(badNC8) > 0 {
			sample := badNC8
			if len(sample) > 6 {
				sample = sample[:6]
			}
			checks = append(checks, AuditCheck{
				Status:     "warn",
				Title:      fmt.Sprintf("%d produse au cod NC8 (ProductCommodityCode) absent din NC8 rev. 2026", len(badNC8)),
				Desc:       "Exemple: " + strings.Join(sample, ", "),
				ActionText: "Deschide Produse",
				ActionView: "products",
			})
		}
	}

	issueCount := 0
	for _, c := range checks {
		if c.Status != "ok" {
			issueCount++
		}
	}

	return AuditReport{
		Checks:     checks,
		IssueCount: issueCount,
		TrialBalance: TrialBalanceSummary{
			OpenD:     openD,
			OpenC:     openC,
			CloseD:    closeD,
			CloseC:    closeC,
			DiffOpen:  diffOpen,
			DiffClose: diffClose,
		},
	}
}

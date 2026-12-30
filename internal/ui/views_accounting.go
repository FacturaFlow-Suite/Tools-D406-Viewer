package ui

import (
	"fmt"
	"strings"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/container"
	"fyne.io/fyne/v2/dialog"
	"fyne.io/fyne/v2/widget"

	"FacturaFlow-Tools/D406-Viewer/internal/saft"
)

func (a *App) renderGLTransactions() {
	d := a.doc
	gl := &d.GeneralLedger

	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după ID tranzacție, descriere, jurnal, dată...")

	jOpts := []string{"Toate jurnalele"}
	jIDByLabel := map[string]string{"Toate jurnalele": ""}
	for _, j := range gl.Journals {
		lbl := fmt.Sprintf("%s — %s (%d)", j.ID, j.Description, j.TxCount)
		jOpts = append(jOpts, lbl)
		jIDByLabel[lbl] = j.ID
	}
	jSelect := widget.NewSelect(jOpts, nil)
	jSelect.Selected = "Toate jurnalele"

	unbalChk := widget.NewCheck("Doar neechilibrate (D ≠ C)", nil)
	unbalChk.Checked = a.filterGLUnbalanced
	a.filterGLUnbalanced = false

	totalsLbl := widget.NewLabel("")

	var filtered []*saft.Transaction
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		jID := jIDByLabel[jSelect.Selected]
		unbal := unbalChk.Checked
		filtered = filtered[:0]
		var sumD, sumC float64
		for _, tx := range gl.Transactions {
			if q != "" &&
				!strings.Contains(strings.ToLower(tx.ID), q) &&
				!strings.Contains(strings.ToLower(tx.Description), q) &&
				!strings.Contains(strings.ToLower(tx.JournalID), q) &&
				!strings.Contains(tx.Date, q) {
				continue
			}
			if jID != "" && tx.JournalID != jID {
				continue
			}
			if unbal && tx.IsBalanced {
				continue
			}
			filtered = append(filtered, tx)
			sumD += tx.TotalDebit
			sumC += tx.TotalCredit
		}
		totalsLbl.SetText(fmt.Sprintf("Tranzacții: %d | Total Debit: %.2f | Total Credit: %.2f | Diferență: %.2f",
			len(filtered), sumD, sumC, sumD-sumC))
	}
	refresh()

	headers := []string{"Dată", "Jurnal", "ID Tranzacție", "Descriere", "Linii", "Total Debit", "Total Credit", "Stare"}
	widths := []float32{100, 90, 150, 260, 60, 120, 120, 110}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			tx := filtered[row]
			switch col {
			case 0:
				return tx.Date
			case 1:
				return tx.JournalID
			case 2:
				return tx.ID
			case 3:
				return tx.Description
			case 4:
				return fmt.Sprintf("%d", tx.LineCount)
			case 5:
				return fmtMoney(tx.TotalDebit, "")
			case 6:
				return fmtMoney(tx.TotalCredit, "")
			case 7:
				if tx.IsBalanced {
					return "OK"
				}
				return fmt.Sprintf("Dif: %.2f", tx.Diff)
			}
			return ""
		},
		func(row int) {
			a.openTransactionDialog(filtered[row])
		},
	)

	onFilter := func() { refresh(); tbl.Refresh() }
	qEntry.OnChanged = func(_ string) { onFilter() }
	jSelect.OnChanged = func(_ string) { onFilter() }
	unbalChk.OnChanged = func(_ bool) { onFilter() }

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, tx := range filtered {
			rows = append(rows, []string{
				tx.Date, tx.JournalID, tx.ID, tx.Description,
				fmt.Sprintf("%d", tx.LineCount),
				fmtMoney(tx.TotalDebit, ""), fmtMoney(tx.TotalCredit, ""), fmtMoney(tx.Diff, ""),
			})
		}
		a.exportCSV("registru_jurnal_tranzactii.csv", headers, rows)
	})

	toolbar := container.NewBorder(nil, nil, nil, container.NewHBox(jSelect, unbalChk, csvBtn), qEntry)
	top := container.NewVBox(toolbar, totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openTransactionDialog(tx *saft.Transaction) {
	d := a.doc
	idE := widget.NewEntry()
	idE.SetText(tx.ID)
	dateE := widget.NewEntry()
	dateE.SetText(tx.Date)
	glDateE := widget.NewEntry()
	glDateE.SetText(tx.GLDate)
	descE := widget.NewEntry()
	descE.SetText(tx.Description)
	if !a.editMode {
		for _, e := range []*widget.Entry{idE, dateE, glDateE, descE} {
			e.Disable()
		}
	}

	form := widget.NewForm(
		widget.NewFormItem("ID Tranzacție", idE),
		widget.NewFormItem("Dată Tranzacție", dateE),
		widget.NewFormItem("Dată GL Posting", glDateE),
		widget.NewFormItem("Descriere", descE),
	)

	statusStr := "Echilibrată ✓"
	if !tx.IsBalanced {
		statusStr = fmt.Sprintf("⚠ Diferență: %.2f", tx.Diff)
	}
	summaryLbl := widget.NewLabelWithStyle(
		fmt.Sprintf("Debit: %.2f | Credit: %.2f | %s (click pe o linie pentru editare)", tx.TotalDebit, tx.TotalCredit, statusStr),
		fyne.TextAlignLeading, fyne.TextStyle{Bold: true},
	)

	lineHeaders := []string{"Cont", "Descriere", "Debit", "Credit", "Cod Taxă"}
	lineWidths := []float32{95, 290, 105, 105, 95}
	var dlg dialog.Dialog
	lineTbl := makeDataTable(
		lineHeaders, lineWidths,
		func() int { return len(tx.Lines) },
		func(r, c int) string {
			l := tx.Lines[r]
			switch c {
			case 0:
				if !saft.IsValidAccountID(d, l.AccountID) {
					return "⚠ " + l.AccountID
				}
				return l.AccountID
			case 1:
				return l.Description
			case 2:
				return fmtMoney(l.Debit, "")
			case 3:
				return fmtMoney(l.Credit, "")
			case 4:
				return l.TaxCode
			}
			return ""
		},
		func(r int) {
			a.openGLLineEditDialog(tx.Lines[r], func() {
				if dlg != nil {
					dlg.Hide()
				}
				a.openTransactionDialog(tx)
			})
		},
	)

	body := container.NewBorder(
		container.NewVBox(form, summaryLbl, widget.NewSeparator()),
		nil, nil, nil,
		lineTbl,
	)

	dlg = dialog.NewCustomConfirm("Notă Contabilă "+tx.ID, "Salvează Antet", "Închide", body, func(ok bool) {
		if !ok || !a.editMode {
			return
		}
		target := "Notă " + tx.ID
		apply := func(field, oldVal, newVal string) {
			if oldVal == newVal {
				return
			}
			d.UpdateTransactionField(tx, field, newVal, a.noms)
			d.RecordChange("Registru Jurnal", target, field, oldVal, newVal, func() {
				d.UpdateTransactionField(tx, field, oldVal, a.noms)
			})
		}
		apply("id", tx.ID, strings.TrimSpace(idE.Text))
		apply("date", tx.Date, strings.TrimSpace(dateE.Text))
		apply("glDate", tx.GLDate, strings.TrimSpace(glDateE.Text))
		apply("description", tx.Description, strings.TrimSpace(descE.Text))
		a.onDataChanged()
	}, a.win)
	dlg.Resize(fyne.NewSize(780, 600))
	dlg.Show()
}

func (a *App) renderGLLines() {
	d := a.doc
	gl := &d.GeneralLedger

	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută în descriere, partener, cod taxă, ID tranzacție...")
	accEntry := widget.NewEntry()
	accEntry.SetPlaceHolder("Cont (ex: 4111)")
	accEntry.SetText(a.filterGLLinesAcc)
	a.filterGLLinesAcc = ""

	jOpts := []string{"Toate jurnalele"}
	for _, j := range gl.Journals {
		jOpts = append(jOpts, j.ID)
	}
	jSelect := widget.NewSelect(jOpts, nil)
	jSelect.Selected = "Toate jurnalele"

	totalsLbl := widget.NewLabel("")

	var filtered []*saft.GLLine
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		acc := strings.ToLower(strings.TrimSpace(accEntry.Text))
		jID := jSelect.Selected
		if jID == "Toate jurnalele" {
			jID = ""
		}
		filtered = filtered[:0]
		var sumD, sumC float64
		for _, l := range gl.Lines {
			if acc != "" && !strings.HasPrefix(strings.ToLower(l.AccountID), acc) {
				continue
			}
			if jID != "" && l.JournalID != jID {
				continue
			}
			if q != "" &&
				!strings.Contains(strings.ToLower(l.Description), q) &&
				!strings.Contains(strings.ToLower(l.TransactionID), q) &&
				!strings.Contains(strings.ToLower(l.PartnerName), q) &&
				!strings.Contains(strings.ToLower(l.PartnerID), q) &&
				!strings.Contains(strings.ToLower(l.AccountID), q) &&
				!strings.Contains(strings.ToLower(l.TaxCode), q) {
				continue
			}
			filtered = append(filtered, l)
			sumD += l.Debit
			sumC += l.Credit
		}
		totalsLbl.SetText(fmt.Sprintf("Linii filtrate: %d | Total Debit: %.2f | Total Credit: %.2f | Sold (D-C): %.2f",
			len(filtered), sumD, sumC, sumD-sumC))
	}
	refresh()

	headers := []string{"Dată", "Jurnal", "Cont", "Partener", "Descriere", "Debit", "Credit", "Cod Taxă"}
	widths := []float32{95, 75, 95, 190, 260, 110, 110, 90}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			l := filtered[row]
			switch col {
			case 0:
				return l.TransactionDate
			case 1:
				return l.JournalID
			case 2:
				if !saft.IsValidAccountID(d, l.AccountID) {
					return "⚠ " + l.AccountID
				}
				return l.AccountID
			case 3:
				if l.PartnerName != "" {
					return l.PartnerName
				}
				return l.PartnerID
			case 4:
				return l.Description
			case 5:
				if l.Debit != 0 {
					return fmtMoney(l.Debit, "")
				}
				return ""
			case 6:
				if l.Credit != 0 {
					return fmtMoney(l.Credit, "")
				}
				return ""
			case 7:
				return l.TaxCode
			}
			return ""
		},
		func(row int) {
			a.openGLLineEditDialog(filtered[row], nil)
		},
	)

	onFilter := func() { refresh(); tbl.Refresh() }
	qEntry.OnChanged = func(_ string) { onFilter() }
	accEntry.OnChanged = func(_ string) { onFilter() }
	jSelect.OnChanged = func(_ string) { onFilter() }

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, l := range filtered {
			rows = append(rows, []string{
				l.TransactionDate, l.JournalID, l.TransactionID, l.AccountID,
				l.PartnerID, l.PartnerName, l.Description,
				fmtMoney(l.Debit, ""), fmtMoney(l.Credit, ""), l.TaxCode,
			})
		}
		a.exportCSV("linii_contabile.csv",
			[]string{"Data", "Jurnal", "ID Tranzactie", "Cont", "Partener ID", "Partener", "Descriere", "Debit", "Credit", "Cod Taxa"},
			rows)
	})

	accWrap := container.NewGridWrap(fyne.NewSize(140, 36), accEntry)
	toolbar := container.NewBorder(nil, nil, nil, container.NewHBox(accWrap, jSelect, csvBtn), qEntry)
	top := container.NewVBox(toolbar, totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openGLLineEditDialog(ln *saft.GLLine, afterSave func()) {
	d := a.doc
	accE := widget.NewEntry()
	accE.SetText(ln.AccountID)
	descE := widget.NewEntry()
	descE.SetText(ln.Description)
	debE := widget.NewEntry()
	debE.SetText(fmtMoney(ln.Debit, ""))
	credE := widget.NewEntry()
	credE.SetText(fmtMoney(ln.Credit, ""))
	tcE := widget.NewEntry()
	tcE.SetText(ln.TaxCode)

	if !a.editMode {
		for _, e := range []*widget.Entry{accE, descE, debE, credE, tcE} {
			e.Disable()
		}
	}

	taxHint := ""
	if ln.TaxCode != "" {
		if desc, inact, ok := a.noms.LookupTaxCode(ln.TaxCode); ok {
			taxHint = "Cod Taxă ANAF: " + desc
			if inact {
				taxHint = "[INACTIV] " + taxHint
			}
		} else {
			taxHint = "⚠ Cod Taxă necunoscut în nomenclatorul ANAF"
		}
	}
	hintLbl := widget.NewLabelWithStyle(taxHint, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})
	hintLbl.Wrapping = fyne.TextWrapWord

	form := widget.NewForm(
		widget.NewFormItem("AccountID", accE),
		widget.NewFormItem("Descriere", descE),
		widget.NewFormItem("Debit", debE),
		widget.NewFormItem("Credit", credE),
		widget.NewFormItem("Cod Taxă", tcE),
	)

	dlg := dialog.NewCustomConfirm(
		fmt.Sprintf("Linie Contabilă — Notă %s", ln.TransactionID),
		"Salvează", "Anulează",
		container.NewVBox(form, hintLbl),
		func(ok bool) {
			if !ok || !a.editMode {
				return
			}
			target := fmt.Sprintf("Notă %s · Rec %s", ln.TransactionID, ln.RecordID)
			apply := func(field, oldVal, newVal string) {
				if oldVal == newVal {
					return
				}
				d.UpdateGLLineField(ln, field, newVal, a.noms)
				d.RecordChange("Linii Contabile", target, field, oldVal, newVal, func() {
					d.UpdateGLLineField(ln, field, oldVal, a.noms)
				})
			}
			apply("accountId", ln.AccountID, strings.TrimSpace(accE.Text))
			apply("description", ln.Description, strings.TrimSpace(descE.Text))
			apply("debit", fmtMoney(ln.Debit, ""), strings.TrimSpace(debE.Text))
			apply("credit", fmtMoney(ln.Credit, ""), strings.TrimSpace(credE.Text))
			apply("taxCode", ln.TaxCode, strings.TrimSpace(tcE.Text))
			a.onDataChanged()
			if afterSave != nil {
				afterSave()
			}
		}, a.win)
	dlg.Resize(fyne.NewSize(520, 380))
	dlg.Show()
}

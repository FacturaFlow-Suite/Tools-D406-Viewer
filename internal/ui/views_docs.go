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

func (a *App) renderInvoices(isSales bool) {
	d := a.doc
	grp := &d.SourceDocuments.PurchaseInvoices
	partnerCol := "Furnizor"
	sectionName := "Facturi Achiziție"
	csvName := "facturi_achizitie.csv"
	initQ := a.filterPurchQ
	a.filterPurchQ = ""
	if isSales {
		grp = &d.SourceDocuments.SalesInvoices
		partnerCol = "Client"
		sectionName = "Facturi Vânzare"
		csvName = "facturi_vanzare.csv"
		initQ = a.filterSalesQ
		a.filterSalesQ = ""
	}

	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder(fmt.Sprintf("Caută după nr. factură, %s, CUI, dată...", strings.ToLower(partnerCol)))
	qEntry.SetText(initQ)
	totalsLbl := widget.NewLabel("")

	var filtered []*saft.Invoice
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		filtered = filtered[:0]
		var net, tax, gross float64
		for _, inv := range grp.Invoices {
			if q != "" &&
				!strings.Contains(strings.ToLower(inv.InvoiceNo), q) &&
				!strings.Contains(strings.ToLower(inv.PartnerName), q) &&
				!strings.Contains(strings.ToLower(inv.PartnerID), q) &&
				!strings.Contains(inv.Date, q) {
				continue
			}
			filtered = append(filtered, inv)
			net += inv.Net
			tax += inv.Tax
			gross += inv.Gross
		}
		totalsLbl.SetText(fmt.Sprintf("Facturi: %d | Total Net: %.2f | Total TVA: %.2f | Total Brut: %.2f",
			len(filtered), net, tax, gross))
	}
	refresh()

	headers := []string{"Nr. Factură", "Dată", partnerCol, "Cont", "Tip", "Linii", "Net", "TVA", "Total Brut"}
	widths := []float32{140, 95, 250, 85, 65, 60, 110, 100, 115}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			inv := filtered[row]
			switch col {
			case 0:
				return inv.InvoiceNo
			case 1:
				return inv.Date
			case 2:
				return inv.PartnerName
			case 3:
				if !saft.IsValidAccountID(d, inv.AccountID) {
					return "⚠ " + inv.AccountID
				}
				return inv.AccountID
			case 4:
				return inv.Type
			case 5:
				bad := false
				for _, l := range inv.Lines {
					if !saft.IsValidAccountID(d, l.AccountID) {
						bad = true
						break
					}
				}
				if bad {
					return fmt.Sprintf("%d ⚠", inv.LineCount)
				}
				return fmt.Sprintf("%d", inv.LineCount)
			case 6:
				return fmtMoney(inv.Net, "")
			case 7:
				return fmtMoney(inv.Tax, "")
			case 8:
				return fmtMoney(inv.Gross, "")
			}
			return ""
		},
		func(row int) {
			a.openInvoiceDialog(filtered[row], sectionName)
		},
	)

	qEntry.OnChanged = func(_ string) { refresh(); tbl.Refresh() }
	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, i := range filtered {
			rows = append(rows, []string{
				i.InvoiceNo, i.Date, i.PartnerID, i.PartnerName, i.AccountID, i.Type,
				fmt.Sprintf("%d", i.LineCount),
				fmtMoney(i.Net, ""), fmtMoney(i.Tax, ""), fmtMoney(i.Gross, ""), i.Currency,
			})
		}
		a.exportCSV(csvName,
			[]string{"Nr Factura", "Data", "Partener ID", "Partener", "Cont", "Tip", "Linii", "Net", "TVA", "Total Brut", "Moneda"},
			rows)
	})

	top := container.NewVBox(container.NewBorder(nil, nil, nil, csvBtn, qEntry), totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openInvoiceDialog(inv *saft.Invoice, section string) {
	d := a.doc
	noE := widget.NewEntry()
	noE.SetText(inv.InvoiceNo)
	dateE := widget.NewEntry()
	dateE.SetText(inv.Date)
	accE := widget.NewEntry()
	accE.SetText(inv.AccountID)
	typeE := widget.NewEntry()
	typeE.SetText(inv.Type)
	partE := widget.NewEntry()
	partE.SetText(inv.PartnerID)
	if !a.editMode {
		for _, e := range []*widget.Entry{noE, dateE, accE, typeE, partE} {
			e.Disable()
		}
	}

	typeHint := ""
	if it, ok := a.noms.LookupInvoiceType(inv.Type); ok {
		typeHint = fmt.Sprintf("Tip %s: %s (%s)", it.Code, it.DescRO, it.CategoryRO)
	}
	hintLbl := widget.NewLabelWithStyle(
		fmt.Sprintf("Partener: %s | %s", inv.PartnerName, typeHint),
		fyne.TextAlignLeading, fyne.TextStyle{Italic: true},
	)
	hintLbl.Wrapping = fyne.TextWrapWord

	form := widget.NewForm(
		widget.NewFormItem("Nr. Factură", noE),
		widget.NewFormItem("Dată Factură", dateE),
		widget.NewFormItem("Cont Antet", accE),
		widget.NewFormItem("Tip Factură (EN16931)", typeE),
		widget.NewFormItem("ID Partener", partE),
	)

	totalsLbl := widget.NewLabelWithStyle(
		fmt.Sprintf("Net: %s | TVA: %s | Total Brut: %s (click pe o linie pentru editare)",
			fmtMoney(inv.Net, inv.Currency), fmtMoney(inv.Tax, inv.Currency), fmtMoney(inv.Gross, inv.Currency)),
		fyne.TextAlignLeading, fyne.TextStyle{Bold: true},
	)

	lineHeaders := []string{"#", "Cont", "Descriere", "Cant.", "Preț", "Valoare", "TVA", "D/C", "Cod TVA"}
	lineWidths := []float32{45, 85, 220, 70, 85, 95, 85, 45, 85}
	var dlg dialog.Dialog
	lineTbl := makeDataTable(
		lineHeaders, lineWidths,
		func() int { return len(inv.Lines) },
		func(r, c int) string {
			l := inv.Lines[r]
			switch c {
			case 0:
				return l.LineNumber
			case 1:
				if !saft.IsValidAccountID(d, l.AccountID) {
					return "⚠ " + l.AccountID
				}
				return l.AccountID
			case 2:
				return l.Description
			case 3:
				return fmt.Sprintf("%.2f", l.Quantity)
			case 4:
				return fmtMoney(l.UnitPrice, "")
			case 5:
				return fmtMoney(l.Amount, "")
			case 6:
				return fmtMoney(l.TaxAmount, "")
			case 7:
				return l.DC
			case 8:
				return l.TaxCode
			}
			return ""
		},
		func(r int) {
			a.openInvoiceLineEditDialog(inv, inv.Lines[r], section, func() {
				if dlg != nil {
					dlg.Hide()
				}
				a.openInvoiceDialog(inv, section)
			})
		},
	)

	body := container.NewBorder(
		container.NewVBox(hintLbl, form, totalsLbl, widget.NewSeparator()),
		nil, nil, nil,
		lineTbl,
	)

	dlg = dialog.NewCustomConfirm("Factură "+inv.InvoiceNo, "Salvează Antet", "Închide", body, func(ok bool) {
		if !ok || !a.editMode {
			return
		}
		target := "Factură " + inv.InvoiceNo
		apply := func(field, oldVal, newVal string) {
			if oldVal == newVal {
				return
			}
			d.UpdateInvoiceField(inv, field, newVal, a.noms)
			d.RecordChange(section, target, field, oldVal, newVal, func() {
				d.UpdateInvoiceField(inv, field, oldVal, a.noms)
			})
		}
		apply("invoiceNo", inv.InvoiceNo, strings.TrimSpace(noE.Text))
		apply("date", inv.Date, strings.TrimSpace(dateE.Text))
		apply("accountId", inv.AccountID, strings.TrimSpace(accE.Text))
		apply("type", inv.Type, strings.TrimSpace(typeE.Text))
		apply("partnerId", inv.PartnerID, strings.TrimSpace(partE.Text))
		a.onDataChanged()
	}, a.win)
	dlg.Resize(fyne.NewSize(860, 640))
	dlg.Show()
}

func (a *App) openInvoiceLineEditDialog(inv *saft.Invoice, ln *saft.InvoiceLine, section string, afterSave func()) {
	d := a.doc
	accE := widget.NewEntry()
	accE.SetText(ln.AccountID)
	descE := widget.NewEntry()
	descE.SetText(ln.Description)
	qtyE := widget.NewEntry()
	qtyE.SetText(fmt.Sprintf("%.4f", ln.Quantity))
	upE := widget.NewEntry()
	upE.SetText(fmtMoney(ln.UnitPrice, ""))
	amtE := widget.NewEntry()
	amtE.SetText(fmtMoney(ln.Amount, ""))
	taxE := widget.NewEntry()
	taxE.SetText(fmtMoney(ln.TaxAmount, ""))
	dcSel := widget.NewSelect([]string{"C", "D"}, nil)
	dcSel.SetSelected(ln.DC)
	tcE := widget.NewEntry()
	tcE.SetText(ln.TaxCode)

	if !a.editMode {
		for _, e := range []*widget.Entry{accE, descE, qtyE, upE, amtE, taxE, tcE} {
			e.Disable()
		}
		dcSel.Disable()
	}

	taxHint := ""
	if ln.TaxCode != "" {
		if desc, inact, ok := a.noms.LookupTaxCode(ln.TaxCode); ok {
			taxHint = "Cod TVA ANAF: " + desc
			if inact {
				taxHint = "[INACTIV] " + taxHint
			}
		} else {
			taxHint = "⚠ Cod TVA necunoscut în nomenclatorul ANAF"
		}
	}
	hintLbl := widget.NewLabelWithStyle(taxHint, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})
	hintLbl.Wrapping = fyne.TextWrapWord

	form := widget.NewForm(
		widget.NewFormItem("AccountID", accE),
		widget.NewFormItem("Descriere", descE),
		widget.NewFormItem("Cantitate", qtyE),
		widget.NewFormItem("Preț Unitar", upE),
		widget.NewFormItem("Valoare Netă", amtE),
		widget.NewFormItem("Valoare TVA", taxE),
		widget.NewFormItem("Debit / Credit", dcSel),
		widget.NewFormItem("Cod TVA (TaxCode)", tcE),
	)

	dlg := dialog.NewCustomConfirm(
		fmt.Sprintf("Factură %s · Linia %s", inv.InvoiceNo, ln.LineNumber),
		"Salvează", "Anulează",
		container.NewVBox(form, hintLbl),
		func(ok bool) {
			if !ok || !a.editMode {
				return
			}
			target := fmt.Sprintf("Factură %s · Linia %s", inv.InvoiceNo, ln.LineNumber)
			apply := func(field, oldVal, newVal string) {
				if oldVal == newVal {
					return
				}
				d.UpdateInvoiceLineField(inv, ln, field, newVal, a.noms)
				d.RecordChange(section, target, field, oldVal, newVal, func() {
					d.UpdateInvoiceLineField(inv, ln, field, oldVal, a.noms)
				})
			}
			apply("accountId", ln.AccountID, strings.TrimSpace(accE.Text))
			apply("description", ln.Description, strings.TrimSpace(descE.Text))
			apply("quantity", fmt.Sprintf("%.4f", ln.Quantity), strings.TrimSpace(qtyE.Text))
			apply("unitPrice", fmtMoney(ln.UnitPrice, ""), strings.TrimSpace(upE.Text))
			apply("amount", fmtMoney(ln.Amount, ""), strings.TrimSpace(amtE.Text))
			apply("taxAmount", fmtMoney(ln.TaxAmount, ""), strings.TrimSpace(taxE.Text))
			apply("dc", ln.DC, dcSel.Selected)
			apply("taxCode", ln.TaxCode, strings.TrimSpace(tcE.Text))
			a.onDataChanged()
			if afterSave != nil {
				afterSave()
			}
		}, a.win)
	dlg.Resize(fyne.NewSize(560, 480))
	dlg.Show()
}

func (a *App) renderPayments() {
	d := a.doc
	all := d.SourceDocuments.Payments.Payments
	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după referință, partener, descriere, dată...")
	totalsLbl := widget.NewLabel("")

	var filtered []*saft.Payment
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		filtered = filtered[:0]
		var sumD, sumC float64
		for _, p := range all {
			if q != "" &&
				!strings.Contains(strings.ToLower(p.RefNo), q) &&
				!strings.Contains(strings.ToLower(p.Description), q) &&
				!strings.Contains(strings.ToLower(p.PartnerName), q) &&
				!strings.Contains(p.Date, q) {
				continue
			}
			filtered = append(filtered, p)
			sumD += p.Debit
			sumC += p.Credit
		}
		totalsLbl.SetText(fmt.Sprintf("Plăți / Încasări: %d | Total Debit: %.2f | Total Credit: %.2f", len(filtered), sumD, sumC))
	}
	refresh()

	headers := []string{"Referință", "Dată", "Metodă", "Partener", "Descriere", "Debit", "Credit"}
	widths := []float32{140, 95, 75, 220, 260, 110, 110}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			p := filtered[row]
			switch col {
			case 0:
				return p.RefNo
			case 1:
				return p.Date
			case 2:
				return p.Method
			case 3:
				return p.PartnerName
			case 4:
				return p.Description
			case 5:
				if p.Debit != 0 {
					return fmtMoney(p.Debit, "")
				}
				return ""
			case 6:
				if p.Credit != 0 {
					return fmtMoney(p.Credit, "")
				}
				return ""
			}
			return ""
		},
		func(row int) {
			a.openPaymentDialog(filtered[row])
		},
	)

	qEntry.OnChanged = func(_ string) { refresh(); tbl.Refresh() }
	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, p := range filtered {
			rows = append(rows, []string{p.RefNo, p.Date, p.Method, p.PartnerName, p.Description, fmtMoney(p.Debit, ""), fmtMoney(p.Credit, "")})
		}
		a.exportCSV("plati_incasari.csv", headers, rows)
	})

	top := container.NewVBox(container.NewBorder(nil, nil, nil, csvBtn, qEntry), totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openPaymentDialog(p *saft.Payment) {
	d := a.doc
	refE := widget.NewEntry()
	refE.SetText(p.RefNo)
	dateE := widget.NewEntry()
	dateE.SetText(p.Date)
	methE := widget.NewEntry()
	methE.SetText(p.Method)
	descE := widget.NewEntry()
	descE.SetText(p.Description)
	if !a.editMode {
		for _, e := range []*widget.Entry{refE, dateE, methE, descE} {
			e.Disable()
		}
	}

	methHint := ""
	if info, ok := a.noms.LookupPaymentMethod(p.Method); ok {
		methHint = "Metodă ANAF: " + info.DescRO
	}
	hintLbl := widget.NewLabelWithStyle(methHint, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})

	form := widget.NewForm(
		widget.NewFormItem("Referință", refE),
		widget.NewFormItem("Dată", dateE),
		widget.NewFormItem("Metodă Plată", methE),
		widget.NewFormItem("Descriere", descE),
	)

	lineHeaders := []string{"Linie", "Cont", "Partener", "D/C", "Sumă", "Monedă"}
	lineWidths := []float32{60, 100, 240, 50, 110, 70}
	var dlg dialog.Dialog
	lineTbl := makeDataTable(
		lineHeaders, lineWidths,
		func() int { return len(p.Lines) },
		func(r, c int) string {
			l := p.Lines[r]
			switch c {
			case 0:
				return l.LineNumber
			case 1:
				return l.AccountID
			case 2:
				if l.PartnerName != "" {
					return l.PartnerName
				}
				return l.PartnerID
			case 3:
				return l.DC
			case 4:
				return fmtMoney(l.Amount, "")
			case 5:
				return l.Currency
			}
			return ""
		},
		func(r int) {
			ln := p.Lines[r]
			accE := widget.NewEntry()
			accE.SetText(ln.AccountID)
			dcSel := widget.NewSelect([]string{"D", "C"}, nil)
			dcSel.SetSelected(ln.DC)
			amtE := widget.NewEntry()
			amtE.SetText(fmtMoney(ln.Amount, ""))
			if !a.editMode {
				accE.Disable()
				dcSel.Disable()
				amtE.Disable()
			}
			lf := widget.NewForm(
				widget.NewFormItem("AccountID", accE),
				widget.NewFormItem("D/C", dcSel),
				widget.NewFormItem("Sumă", amtE),
			)
			ld := dialog.NewCustomConfirm("Linie Plată "+ln.LineNumber, "Salvează", "Anulează", lf, func(ok bool) {
				if !ok || !a.editMode {
					return
				}
				target := fmt.Sprintf("Plată %s · Linia %s", p.RefNo, ln.LineNumber)
				apply := func(field, oldVal, newVal string) {
					if oldVal == newVal {
						return
					}
					d.UpdatePaymentLineField(p, ln, field, newVal, a.noms)
					d.RecordChange("Plăți & Încasări", target, field, oldVal, newVal, func() {
						d.UpdatePaymentLineField(p, ln, field, oldVal, a.noms)
					})
				}
				apply("accountId", ln.AccountID, strings.TrimSpace(accE.Text))
				apply("dc", ln.DC, dcSel.Selected)
				apply("amount", fmtMoney(ln.Amount, ""), strings.TrimSpace(amtE.Text))
				a.onDataChanged()
				if dlg != nil {
					dlg.Hide()
				}
				a.openPaymentDialog(p)
			}, a.win)
			ld.Resize(fyne.NewSize(420, 260))
			ld.Show()
		},
	)

	body := container.NewBorder(container.NewVBox(hintLbl, form, widget.NewSeparator()), nil, nil, nil, lineTbl)
	dlg = dialog.NewCustomConfirm("Plată "+p.RefNo, "Salvează Antet", "Închide", body, func(ok bool) {
		if !ok || !a.editMode {
			return
		}
		target := "Plată " + p.RefNo
		apply := func(field, oldVal, newVal string) {
			if oldVal == newVal {
				return
			}
			d.UpdatePaymentField(p, field, newVal, a.noms)
			d.RecordChange("Plăți & Încasări", target, field, oldVal, newVal, func() {
				d.UpdatePaymentField(p, field, oldVal, a.noms)
			})
		}
		apply("refNo", p.RefNo, strings.TrimSpace(refE.Text))
		apply("date", p.Date, strings.TrimSpace(dateE.Text))
		apply("method", p.Method, strings.TrimSpace(methE.Text))
		apply("description", p.Description, strings.TrimSpace(descE.Text))
		a.onDataChanged()
	}, a.win)
	dlg.Resize(fyne.NewSize(740, 560))
	dlg.Show()
}

func (a *App) renderStockMovements() {
	list := a.doc.SourceDocuments.MovementOfGoods.Movements
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <MovementOfGoods> nu conține înregistrări (raportare la cerere - Stocuri).")))
		return
	}
	headers := []string{"Referință", "Dată", "Tip Mișcare", "Descriere ANAF", "Linii", "Cantitate", "Valoare Contabilă"}
	widths := []float32{140, 100, 90, 280, 65, 110, 130}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		m := list[r]
		switch c {
		case 0:
			return m.Reference
		case 1:
			return m.Date
		case 2:
			return m.MovementType
		case 3:
			if info, ok := a.noms.LookupStockMovement(m.MovementType); ok {
				return info.DescRO
			}
			return ""
		case 4:
			return fmt.Sprintf("%d", m.LineCount)
		case 5:
			return fmtQty(m.TotalQty)
		case 6:
			return fmtMoney(m.TotalValue, "")
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

func (a *App) renderAssetTransactions() {
	list := a.doc.SourceDocuments.AssetTransactions.Transactions
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <AssetTransactions> nu conține înregistrări (raportare anuală - Active).")))
		return
	}
	headers := []string{"Tx ID", "Asset ID", "Dată", "Tip Tranzacție", "Descriere ANAF", "Descriere", "Valoare"}
	widths := []float32{130, 110, 95, 95, 220, 220, 120}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		t := list[r]
		switch c {
		case 0:
			return t.TxID
		case 1:
			return t.AssetID
		case 2:
			return t.TxDate
		case 3:
			return t.TxType
		case 4:
			if info, ok := a.noms.LookupAssetMovement(t.TxType); ok {
				return info.DescRO
			}
			return ""
		case 5:
			return t.Description
		case 6:
			return fmtMoney(t.TxAmount, "")
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

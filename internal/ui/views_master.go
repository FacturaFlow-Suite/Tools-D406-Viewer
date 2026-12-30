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

func (a *App) renderAccounts() {
	d := a.doc
	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după cont sau denumire...")
	typeSelect := widget.NewSelect([]string{"Toate tipurile", "Activ", "Pasiv", "Bifunctional"}, nil)
	typeSelect.Selected = "Toate tipurile"
	nonZeroChk := widget.NewCheck("Doar sold ≠ 0", nil)
	totalsLbl := widget.NewLabel("")

	var filtered []*saft.Account
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		tp := typeSelect.Selected
		nz := nonZeroChk.Checked
		filtered = filtered[:0]
		var od, oc, cd, cc float64
		for _, acc := range d.MasterFiles.Accounts {
			if q != "" && !strings.Contains(strings.ToLower(acc.ID), q) && !strings.Contains(strings.ToLower(acc.Description), q) {
				continue
			}
			if tp != "" && tp != "Toate tipurile" && acc.Type != tp {
				continue
			}
			if nz && !acc.HasNonZero {
				continue
			}
			filtered = append(filtered, acc)
			od += acc.OpenDebit
			oc += acc.OpenCredit
			cd += acc.CloseDebit
			cc += acc.CloseCredit
		}
		totalsLbl.SetText(fmt.Sprintf("Conturi: %d | Sold Inițial D: %.2f | C: %.2f | Sold Final D: %.2f | C: %.2f",
			len(filtered), od, oc, cd, cc))
	}
	refresh()

	headers := []string{"Cont", "Denumire Cont", "Tip", "Sold Inițial D", "Sold Inițial C", "Sold Final D", "Sold Final C", "Variație"}
	widths := []float32{95, 320, 100, 120, 120, 120, 120, 110}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			acc := filtered[row]
			switch col {
			case 0:
				return acc.ID
			case 1:
				return acc.Description
			case 2:
				return acc.Type
			case 3:
				return fmtMoney(acc.OpenDebit, "")
			case 4:
				return fmtMoney(acc.OpenCredit, "")
			case 5:
				return fmtMoney(acc.CloseDebit, "")
			case 6:
				return fmtMoney(acc.CloseCredit, "")
			case 7:
				return fmtMoney(acc.Variation, "")
			}
			return ""
		},
		func(row int) {
			a.openAccountEditDialog(filtered[row])
		},
	)

	onFilter := func() { refresh(); tbl.Refresh() }
	qEntry.OnChanged = func(_ string) { onFilter() }
	typeSelect.OnChanged = func(_ string) { onFilter() }
	nonZeroChk.OnChanged = func(_ bool) { onFilter() }

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, acc := range filtered {
			rows = append(rows, []string{
				acc.ID, acc.Description, acc.Type,
				fmtMoney(acc.OpenDebit, ""), fmtMoney(acc.OpenCredit, ""),
				fmtMoney(acc.CloseDebit, ""), fmtMoney(acc.CloseCredit, ""),
				fmtMoney(acc.Variation, ""),
			})
		}
		a.exportCSV("plan_conturi.csv", headers, rows)
	})

	toolbar := container.NewBorder(nil, nil, nil, container.NewHBox(typeSelect, nonZeroChk, csvBtn), qEntry)
	top := container.NewVBox(toolbar, totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openAccountEditDialog(acc *saft.Account) {
	d := a.doc
	idE := widget.NewEntry()
	idE.SetText(acc.ID)
	descE := widget.NewEntry()
	descE.SetText(acc.Description)
	stdE := widget.NewEntry()
	stdE.SetText(acc.StandardAccID)
	typeSel := widget.NewSelect([]string{"Activ", "Pasiv", "Bifunctional"}, nil)
	typeSel.SetSelected(acc.Type)
	odE := widget.NewEntry()
	odE.SetText(fmtMoney(acc.OpenDebit, ""))
	ocE := widget.NewEntry()
	ocE.SetText(fmtMoney(acc.OpenCredit, ""))
	cdE := widget.NewEntry()
	cdE.SetText(fmtMoney(acc.CloseDebit, ""))
	ccE := widget.NewEntry()
	ccE.SetText(fmtMoney(acc.CloseCredit, ""))

	if !a.editMode {
		idE.Disable()
		descE.Disable()
		stdE.Disable()
		typeSel.Disable()
		odE.Disable()
		ocE.Disable()
		cdE.Disable()
		ccE.Disable()
	}

	anafHint := "Niciun corespondent standard găsit în planul ANAF"
	if std, ok := a.noms.LookupStandardAccount(d.Header.TaxAccountingBasis, acc.ID); ok {
		anafHint = fmt.Sprintf("Plan ANAF [%s]: %s", d.Header.TaxAccountingBasis, std.DescRO)
	}
	hintLbl := widget.NewLabelWithStyle(anafHint, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})
	hintLbl.Wrapping = fyne.TextWrapWord

	glBtn := widget.NewButton("Vezi liniile contabile pentru acest cont", func() {
		a.filterGLLinesAcc = acc.ID
		a.setView("gl-lines")
	})

	form := widget.NewForm(
		widget.NewFormItem("AccountID", idE),
		widget.NewFormItem("Denumire Cont", descE),
		widget.NewFormItem("StandardAccountID", stdE),
		widget.NewFormItem("Tip Cont", typeSel),
		widget.NewFormItem("Sold Inițial Debit", odE),
		widget.NewFormItem("Sold Inițial Credit", ocE),
		widget.NewFormItem("Sold Final Debit", cdE),
		widget.NewFormItem("Sold Final Credit", ccE),
	)

	body := container.NewVBox(hintLbl, form, glBtn)
	confirmText := "Salvează"
	if !a.editMode {
		confirmText = "OK"
	}

	dlg := dialog.NewCustomConfirm(fmt.Sprintf("Cont %s", acc.ID), confirmText, "Anulează", body, func(ok bool) {
		if !ok || !a.editMode {
			return
		}
		target := "Cont " + acc.ID
		apply := func(field, oldVal, newVal string) {
			if oldVal == newVal {
				return
			}
			d.UpdateAccountField(acc, field, newVal, a.noms)
			d.RecordChange("Plan de Conturi", target, field, oldVal, newVal, func() {
				d.UpdateAccountField(acc, field, oldVal, a.noms)
			})
		}
		apply("id", acc.ID, strings.TrimSpace(idE.Text))
		apply("description", acc.Description, strings.TrimSpace(descE.Text))
		apply("standardId", acc.StandardAccID, strings.TrimSpace(stdE.Text))
		apply("type", acc.Type, typeSel.Selected)
		apply("openDebit", fmtMoney(acc.OpenDebit, ""), strings.TrimSpace(odE.Text))
		apply("openCredit", fmtMoney(acc.OpenCredit, ""), strings.TrimSpace(ocE.Text))
		apply("closeDebit", fmtMoney(acc.CloseDebit, ""), strings.TrimSpace(cdE.Text))
		apply("closeCredit", fmtMoney(acc.CloseCredit, ""), strings.TrimSpace(ccE.Text))
		a.onDataChanged()
	}, a.win)
	dlg.Resize(fyne.NewSize(560, 520))
	dlg.Show()
}

func (a *App) renderPartners(isCustomer bool) {
	d := a.doc
	all := d.MasterFiles.Suppliers
	sectionName := "Furnizori"
	csvName := "furnizori.csv"
	if isCustomer {
		all = d.MasterFiles.Customers
		sectionName = "Clienți"
		csvName = "clienti.csv"
	}

	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după CUI/ID, denumire, oraș, cont...")
	nzChk := widget.NewCheck("Doar cu sold ≠ 0", nil)
	totalsLbl := widget.NewLabel("")

	var filtered []*saft.Partner
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		nz := nzChk.Checked
		filtered = filtered[:0]
		var cd, cc float64
		for _, p := range all {
			if q != "" &&
				!strings.Contains(strings.ToLower(p.ID), q) &&
				!strings.Contains(strings.ToLower(p.Name), q) &&
				!strings.Contains(strings.ToLower(p.City), q) &&
				!strings.Contains(strings.ToLower(p.AccountID), q) {
				continue
			}
			if nz && !p.HasNonZero {
				continue
			}
			filtered = append(filtered, p)
			cd += p.CloseDebit
			cc += p.CloseCredit
		}
		totalsLbl.SetText(fmt.Sprintf("Total %s: %d | Sold Final D: %.2f | Sold Final C: %.2f", sectionName, len(filtered), cd, cc))
	}
	refresh()

	headers := []string{"ID / CUI", "Denumire", "Oraș", "Țară", "Cont", "Sold Inițial D", "Sold Inițial C", "Sold Final D", "Sold Final C"}
	widths := []float32{130, 260, 120, 60, 90, 110, 110, 110, 110}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			p := filtered[row]
			switch col {
			case 0:
				return p.ID
			case 1:
				return p.Name
			case 2:
				return p.City
			case 3:
				return p.Country
			case 4:
				return p.AccountID
			case 5:
				return fmtMoney(p.OpenDebit, "")
			case 6:
				return fmtMoney(p.OpenCredit, "")
			case 7:
				return fmtMoney(p.CloseDebit, "")
			case 8:
				return fmtMoney(p.CloseCredit, "")
			}
			return ""
		},
		func(row int) {
			a.openPartnerEditDialog(filtered[row])
		},
	)

	qEntry.OnChanged = func(_ string) { refresh(); tbl.Refresh() }
	nzChk.OnChanged = func(_ bool) { refresh(); tbl.Refresh() }

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, p := range filtered {
			rows = append(rows, []string{
				p.ID, p.Name, p.City, p.Country, p.AccountID,
				fmtMoney(p.OpenDebit, ""), fmtMoney(p.OpenCredit, ""),
				fmtMoney(p.CloseDebit, ""), fmtMoney(p.CloseCredit, ""),
			})
		}
		a.exportCSV(csvName, headers, rows)
	})

	toolbar := container.NewBorder(nil, nil, nil, container.NewHBox(nzChk, csvBtn), qEntry)
	top := container.NewVBox(toolbar, totalsLbl, widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) openPartnerEditDialog(p *saft.Partner) {
	d := a.doc
	section := "Furnizori"
	if p.IsCustomer {
		section = "Clienți"
	}

	idE := widget.NewEntry()
	idE.SetText(p.ID)
	nameE := widget.NewEntry()
	nameE.SetText(p.Name)
	cityE := widget.NewEntry()
	cityE.SetText(p.City)
	countryE := widget.NewEntry()
	countryE.SetText(p.Country)
	accE := widget.NewEntry()
	accE.SetText(p.AccountID)
	odE := widget.NewEntry()
	odE.SetText(fmtMoney(p.OpenDebit, ""))
	ocE := widget.NewEntry()
	ocE.SetText(fmtMoney(p.OpenCredit, ""))
	cdE := widget.NewEntry()
	cdE.SetText(fmtMoney(p.CloseDebit, ""))
	ccE := widget.NewEntry()
	ccE.SetText(fmtMoney(p.CloseCredit, ""))

	if !a.editMode {
		for _, e := range []*widget.Entry{idE, nameE, cityE, countryE, accE, odE, ocE, cdE, ccE} {
			e.Disable()
		}
	}

	form := widget.NewForm(
		widget.NewFormItem("ID / CUI", idE),
		widget.NewFormItem("Denumire", nameE),
		widget.NewFormItem("Oraș", cityE),
		widget.NewFormItem("Țară (ISO)", countryE),
		widget.NewFormItem("Cont Contabil", accE),
		widget.NewFormItem("Sold Inițial Debit", odE),
		widget.NewFormItem("Sold Inițial Credit", ocE),
		widget.NewFormItem("Sold Final Debit", cdE),
		widget.NewFormItem("Sold Final Credit", ccE),
	)

	// Show related invoices count
	invs := d.SourceDocuments.PurchaseInvoices.Invoices
	if p.IsCustomer {
		invs = d.SourceDocuments.SalesInvoices.Invoices
	}
	invCount := 0
	var invTotal float64
	for _, inv := range invs {
		if inv.PartnerID == p.ID || (p.RegNo != "" && inv.PartnerID == p.RegNo) {
			invCount++
			invTotal += inv.Gross
		}
	}
	relLbl := widget.NewLabel(fmt.Sprintf("Facturi în perioada raportată: %d (Total Brut: %s)", invCount, fmtMoney(invTotal, d.Header.Currency)))

	body := container.NewVScroll(container.NewVBox(form, widget.NewSeparator(), relLbl))
	dlg := dialog.NewCustomConfirm(p.Name, "Salvează", "Anulează", body, func(ok bool) {
		if !ok || !a.editMode {
			return
		}
		target := p.Name
		if target == "" {
			target = p.ID
		}
		apply := func(field, oldVal, newVal string) {
			if oldVal == newVal {
				return
			}
			d.UpdatePartnerField(p, field, newVal, a.noms)
			d.RecordChange(section, target, field, oldVal, newVal, func() {
				d.UpdatePartnerField(p, field, oldVal, a.noms)
			})
		}
		apply("id", p.ID, strings.TrimSpace(idE.Text))
		apply("name", p.Name, strings.TrimSpace(nameE.Text))
		apply("city", p.City, strings.TrimSpace(cityE.Text))
		apply("country", p.Country, strings.TrimSpace(countryE.Text))
		apply("accountId", p.AccountID, strings.TrimSpace(accE.Text))
		apply("openDebit", fmtMoney(p.OpenDebit, ""), strings.TrimSpace(odE.Text))
		apply("openCredit", fmtMoney(p.OpenCredit, ""), strings.TrimSpace(ocE.Text))
		apply("closeDebit", fmtMoney(p.CloseDebit, ""), strings.TrimSpace(cdE.Text))
		apply("closeCredit", fmtMoney(p.CloseCredit, ""), strings.TrimSpace(ccE.Text))
		a.onDataChanged()
	}, a.win)
	dlg.Resize(fyne.NewSize(560, 560))
	dlg.Show()
}

func (a *App) renderProducts() {
	d := a.doc
	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după cod produs, descriere, cod NC8...")
	var filtered []*saft.Product
	refresh := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		filtered = filtered[:0]
		for _, p := range d.MasterFiles.Products {
			if q == "" ||
				strings.Contains(strings.ToLower(p.Code), q) ||
				strings.Contains(strings.ToLower(p.Description), q) ||
				strings.Contains(strings.ToLower(p.CommodityCode), q) {
				filtered = append(filtered, p)
			}
		}
	}
	refresh()

	headers := []string{"Cod Produs", "Descriere", "Cod NC8", "Descriere NC8 (ANAF)", "UM Bază", "UM Standard", "Factor"}
	widths := []float32{130, 260, 100, 260, 80, 90, 75}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			p := filtered[row]
			switch col {
			case 0:
				return p.Code
			case 1:
				return p.Description
			case 2:
				return p.CommodityCode
			case 3:
				if nc, ok := a.noms.LookupNC8(p.CommodityCode); ok {
					return nc.DescRO
				}
				return ""
			case 4:
				return p.UOMBase
			case 5:
				return p.UOMStandard
			case 6:
				return p.ConversionFactor
			}
			return ""
		},
		func(row int) {
			p := filtered[row]
			codeE := widget.NewEntry()
			codeE.SetText(p.Code)
			descE := widget.NewEntry()
			descE.SetText(p.Description)
			ncE := widget.NewEntry()
			ncE.SetText(p.CommodityCode)
			ubE := widget.NewEntry()
			ubE.SetText(p.UOMBase)
			usE := widget.NewEntry()
			usE.SetText(p.UOMStandard)
			cfE := widget.NewEntry()
			cfE.SetText(p.ConversionFactor)
			if !a.editMode {
				for _, e := range []*widget.Entry{codeE, descE, ncE, ubE, usE, cfE} {
					e.Disable()
				}
			}
			form := widget.NewForm(
				widget.NewFormItem("Cod Produs", codeE),
				widget.NewFormItem("Descriere", descE),
				widget.NewFormItem("Cod NC8 (CommodityCode)", ncE),
				widget.NewFormItem("UM Bază", ubE),
				widget.NewFormItem("UM Standard", usE),
				widget.NewFormItem("Factor Conversie", cfE),
			)
			dlg := dialog.NewCustomConfirm("Produs "+p.Code, "Salvează", "Anulează", form, func(ok bool) {
				if !ok || !a.editMode {
					return
				}
				target := "Produs " + p.Code
				apply := func(field, oldVal, newVal string) {
					if oldVal == newVal {
						return
					}
					d.UpdateProductField(p, field, newVal, a.noms)
					d.RecordChange("Produse", target, field, oldVal, newVal, func() {
						d.UpdateProductField(p, field, oldVal, a.noms)
					})
				}
				apply("code", p.Code, strings.TrimSpace(codeE.Text))
				apply("description", p.Description, strings.TrimSpace(descE.Text))
				apply("commodityCode", p.CommodityCode, strings.TrimSpace(ncE.Text))
				apply("uomBase", p.UOMBase, strings.TrimSpace(ubE.Text))
				apply("uomStandard", p.UOMStandard, strings.TrimSpace(usE.Text))
				apply("conversionFactor", p.ConversionFactor, strings.TrimSpace(cfE.Text))
				a.onDataChanged()
			}, a.win)
			dlg.Resize(fyne.NewSize(540, 380))
			dlg.Show()
		},
	)

	qEntry.OnChanged = func(_ string) { refresh(); tbl.Refresh() }
	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, p := range filtered {
			rows = append(rows, []string{p.Code, p.Description, p.CommodityCode, p.UOMBase, p.UOMStandard, p.ConversionFactor})
		}
		a.exportCSV("produse.csv", []string{"Cod", "Descriere", "NC8", "UM Baza", "UM Std", "Factor"}, rows)
	})

	top := container.NewVBox(container.NewBorder(nil, nil, nil, csvBtn, qEntry), widget.NewSeparator())
	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

func (a *App) renderTaxes() {
	d := a.doc
	taxHeaders := []string{"Tip Taxă", "Cod Taxă", "Descriere XML", "Descriere ANAF (2026)", "Cotă (%)", "BaseRate", "Țară"}
	taxWidths := []float32{85, 95, 220, 320, 80, 80, 60}
	taxTbl := makeDataTable(
		taxHeaders, taxWidths,
		func() int { return len(d.MasterFiles.Taxes) },
		func(row, col int) string {
			t := d.MasterFiles.Taxes[row]
			switch col {
			case 0:
				return t.TaxType
			case 1:
				return t.TaxCode
			case 2:
				return t.Description
			case 3:
				desc, inactive, ok := a.noms.LookupTaxCode(t.TaxCode)
				if !ok {
					return "⚠ Necunoscut în ANAF"
				}
				if inactive {
					return "[INACTIV] " + desc
				}
				return desc
			case 4:
				return fmtMoney(t.Percentage, "")
			case 5:
				return fmt.Sprintf("%.4f", t.BaseRate)
			case 6:
				return t.Country
			}
			return ""
		},
		func(row int) {
			t := d.MasterFiles.Taxes[row]
			ttE := widget.NewEntry()
			ttE.SetText(t.TaxType)
			tcE := widget.NewEntry()
			tcE.SetText(t.TaxCode)
			descE := widget.NewEntry()
			descE.SetText(t.Description)
			pctE := widget.NewEntry()
			pctE.SetText(fmtMoney(t.Percentage, ""))
			brE := widget.NewEntry()
			brE.SetText(fmt.Sprintf("%.4f", t.BaseRate))
			cE := widget.NewEntry()
			cE.SetText(t.Country)
			if !a.editMode {
				for _, e := range []*widget.Entry{ttE, tcE, descE, pctE, brE, cE} {
					e.Disable()
				}
			}
			form := widget.NewForm(
				widget.NewFormItem("TaxType", ttE),
				widget.NewFormItem("TaxCode", tcE),
				widget.NewFormItem("Descriere", descE),
				widget.NewFormItem("Procent (%)", pctE),
				widget.NewFormItem("BaseRate", brE),
				widget.NewFormItem("Țară", cE),
			)
			dlg := dialog.NewCustomConfirm("Taxă "+t.TaxCode, "Salvează", "Anulează", form, func(ok bool) {
				if !ok || !a.editMode {
					return
				}
				target := "Taxă " + t.TaxCode
				apply := func(field, oldVal, newVal string) {
					if oldVal == newVal {
						return
					}
					d.UpdateTaxField(t, field, newVal, a.noms)
					d.RecordChange("Taxe & UM", target, field, oldVal, newVal, func() {
						d.UpdateTaxField(t, field, oldVal, a.noms)
					})
				}
				apply("taxType", t.TaxType, strings.TrimSpace(ttE.Text))
				apply("taxCode", t.TaxCode, strings.TrimSpace(tcE.Text))
				apply("description", t.Description, strings.TrimSpace(descE.Text))
				apply("percentage", fmtMoney(t.Percentage, ""), strings.TrimSpace(pctE.Text))
				apply("baseRate", fmt.Sprintf("%.4f", t.BaseRate), strings.TrimSpace(brE.Text))
				apply("country", t.Country, strings.TrimSpace(cE.Text))
				a.onDataChanged()
			}, a.win)
			dlg.Resize(fyne.NewSize(520, 380))
			dlg.Show()
		},
	)

	uomHeaders := []string{"Cod UM", "Descriere XML", "Descriere ANAF (Unitati_masura)"}
	uomWidths := []float32{120, 300, 420}
	uomTbl := makeDataTable(
		uomHeaders, uomWidths,
		func() int { return len(d.MasterFiles.UOMs) },
		func(row, col int) string {
			u := d.MasterFiles.UOMs[row]
			switch col {
			case 0:
				return u.Code
			case 1:
				return u.Description
			case 2:
				if info, ok := a.noms.LookupUOM(u.Code); ok {
					return info.DescRO
				}
				return "⚠ Necunoscut în ANAF"
			}
			return ""
		},
		func(row int) {
			u := d.MasterFiles.UOMs[row]
			cE := widget.NewEntry()
			cE.SetText(u.Code)
			dE := widget.NewEntry()
			dE.SetText(u.Description)
			if !a.editMode {
				cE.Disable()
				dE.Disable()
			}
			form := widget.NewForm(
				widget.NewFormItem("UnitOfMeasure", cE),
				widget.NewFormItem("Descriere", dE),
			)
			dlg := dialog.NewCustomConfirm("UM "+u.Code, "Salvează", "Anulează", form, func(ok bool) {
				if !ok || !a.editMode {
					return
				}
				target := "UM " + u.Code
				if cE.Text != u.Code {
					old := u.Code
					d.UpdateUOMField(u, "code", cE.Text, a.noms)
					d.RecordChange("Taxe & UM", target, "code", old, cE.Text, func() { d.UpdateUOMField(u, "code", old, a.noms) })
				}
				if dE.Text != u.Description {
					old := u.Description
					d.UpdateUOMField(u, "description", dE.Text, a.noms)
					d.RecordChange("Taxe & UM", target, "description", old, dE.Text, func() { d.UpdateUOMField(u, "description", old, a.noms) })
				}
				a.onDataChanged()
			}, a.win)
			dlg.Resize(fyne.NewSize(460, 240))
			dlg.Show()
		},
	)

	tabs := container.NewAppTabs(
		container.NewTabItem(fmt.Sprintf("Tabela de Taxe (%d)", len(d.MasterFiles.Taxes)), taxTbl),
		container.NewTabItem(fmt.Sprintf("Unități de Măsură (%d)", len(d.MasterFiles.UOMs)), uomTbl),
	)
	a.setContent(tabs)
}

func (a *App) renderTaxonomies() {
	list := a.doc.MasterFiles.Taxonomies
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <Taxonomies> nu conține înregistrări în acest fișier XML.")))
		return
	}
	headers := []string{"Referință", "Cod Taxonomie", "Cluster ID", "Context ID", "AccountID"}
	widths := []float32{220, 180, 140, 140, 120}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		t := list[r]
		switch c {
		case 0:
			return t.Reference
		case 1:
			return t.Code
		case 2:
			return t.ClusterID
		case 3:
			return t.ClusterCtx
		case 4:
			return t.AccountID
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

func (a *App) renderAnalysisAndMovements() {
	at := a.doc.MasterFiles.AnalysisTypes
	mt := a.doc.MasterFiles.MovementTypes

	atTbl := makeDataTable(
		[]string{"AnalysisType", "Descriere Tip", "AnalysisID", "Descriere ID"},
		[]float32{130, 280, 140, 320},
		func() int { return len(at) },
		func(r, c int) string {
			x := at[r]
			switch c {
			case 0:
				return x.AnalysisType
			case 1:
				return x.TypeDescription
			case 2:
				return x.AnalysisID
			case 3:
				return x.IDDescription
			}
			return ""
		},
		nil,
	)

	mtTbl := makeDataTable(
		[]string{"MovementType", "Descriere XML", "Descriere ANAF (Nomenclator stocuri)"},
		[]float32{130, 300, 360},
		func() int { return len(mt) },
		func(r, c int) string {
			x := mt[r]
			switch c {
			case 0:
				return x.MovementType
			case 1:
				return x.Description
			case 2:
				if m, ok := a.noms.LookupStockMovement(x.MovementType); ok {
					return m.DescRO
				}
				return ""
			}
			return ""
		},
		nil,
	)

	tabs := container.NewAppTabs(
		container.NewTabItem(fmt.Sprintf("Tipuri Analiză (%d)", len(at)), atTbl),
		container.NewTabItem(fmt.Sprintf("Tipuri Mișcări (%d)", len(mt)), mtTbl),
	)
	a.setContent(tabs)
}

func (a *App) renderPhysicalStock() {
	list := a.doc.MasterFiles.PhysicalStock
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <PhysicalStock> nu conține înregistrări (raportare la cerere - Stocuri).")))
		return
	}
	headers := []string{"Depozit", "Produs", "Cont Stoc", "UM", "Preț Unit.", "Cant. Iniț.", "Val. Iniț.", "Cant. Fin.", "Val. Fin."}
	widths := []float32{110, 140, 110, 70, 100, 100, 110, 100, 110}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		x := list[r]
		switch c {
		case 0:
			return x.WarehouseID
		case 1:
			return x.ProductCode
		case 2:
			return x.StockAccountNo
		case 3:
			return x.UOM
		case 4:
			return fmtMoney(x.UnitPrice, "")
		case 5:
			return fmtQty(x.OpenQty)
		case 6:
			return fmtMoney(x.OpenValue, "")
		case 7:
			return fmtQty(x.CloseQty)
		case 8:
			return fmtMoney(x.CloseValue, "")
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

func (a *App) renderOwners() {
	list := a.doc.MasterFiles.Owners
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <Owners> nu conține înregistrări în acest fișier XML.")))
		return
	}
	headers := []string{"OwnerID", "CUI / RegNo", "Denumire", "Oraș", "Țară", "AccountID"}
	widths := []float32{140, 140, 280, 130, 70, 110}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		o := list[r]
		switch c {
		case 0:
			return o.OwnerID
		case 1:
			return o.RegNo
		case 2:
			return o.Name
		case 3:
			return o.City
		case 4:
			return o.Country
		case 5:
			return o.AccountID
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

func (a *App) renderAssets() {
	list := a.doc.MasterFiles.Assets
	if len(list) == 0 {
		a.setContent(container.NewCenter(widget.NewLabel("Secțiunea <Assets> nu conține înregistrări (raportare anuală - Active).")))
		return
	}
	headers := []string{"AssetID", "Cont", "Descriere", "Dată Achiziție", "Cost Iniț.", "Cost Fin.", "Amort. Per.", "Val. Cont. Fin."}
	widths := []float32{120, 90, 260, 110, 110, 110, 110, 110}
	tbl := makeDataTable(headers, widths, func() int { return len(list) }, func(r, c int) string {
		x := list[r]
		switch c {
		case 0:
			return x.AssetID
		case 1:
			return x.AccountID
		case 2:
			return x.Description
		case 3:
			return x.AcquisitionDate
		case 4:
			return fmtMoney(x.AcqCostBegin, "")
		case 5:
			return fmtMoney(x.AcqCostEnd, "")
		case 6:
			return fmtMoney(x.DepreciationPer, "")
		case 7:
			return fmtMoney(x.BookValueEnd, "")
		}
		return ""
	}, nil)
	a.setContent(tbl)
}

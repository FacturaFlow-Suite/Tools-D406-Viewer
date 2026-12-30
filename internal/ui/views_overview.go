package ui

import (
	"fmt"
	"math"
	"sort"
	"strings"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/container"
	"fyne.io/fyne/v2/dialog"
	"fyne.io/fyne/v2/widget"

	"FacturaFlow-Tools/D406-Viewer/internal/saft"
)

func (a *App) renderDashboard() {
	d := a.doc
	cur := d.Header.Currency
	if cur == "" {
		cur = "RON"
	}
	gl := &d.GeneralLedger
	sales := &d.SourceDocuments.SalesInvoices
	purch := &d.SourceDocuments.PurchaseInvoices
	pay := &d.SourceDocuments.Payments

	glDiff := gl.DeclaredDebit - gl.DeclaredCredit
	glStatus := "Echilibrat ✓"
	if math.Abs(glDiff) >= 0.01 {
		glStatus = fmt.Sprintf("Diferență: %s", fmtMoney(glDiff, cur))
	}

	kpi1 := widget.NewCard("Registru Jurnal — Debit", fmtMoney(gl.DeclaredDebit, cur),
		widget.NewLabel(fmt.Sprintf("Credit: %s | %s", fmtMoney(gl.DeclaredCredit, cur), glStatus)))
	kpi2 := widget.NewCard(fmt.Sprintf("Facturi Vânzare (%d)", len(sales.Invoices)), fmtMoney(sales.TotalGross, cur),
		widget.NewLabel(fmt.Sprintf("Net: %s | TVA: %s", fmtMoney(sales.TotalNet, ""), fmtMoney(sales.TotalTax, ""))))
	kpi3 := widget.NewCard(fmt.Sprintf("Facturi Achiziție (%d)", len(purch.Invoices)), fmtMoney(purch.TotalGross, cur),
		widget.NewLabel(fmt.Sprintf("Net: %s | TVA: %s", fmtMoney(purch.TotalNet, ""), fmtMoney(purch.TotalTax, ""))))
	kpi4 := widget.NewCard(fmt.Sprintf("Plăți & Încasări (%d)", len(pay.Payments)), fmtMoney(math.Max(pay.TotalDebit, pay.TotalCredit), cur),
		widget.NewLabel(fmt.Sprintf("Debit: %s | Credit: %s", fmtMoney(pay.TotalDebit, ""), fmtMoney(pay.TotalCredit, ""))))

	kpiGrid := container.NewGridWithColumns(4, kpi1, kpi2, kpi3, kpi4)

	// Audit section
	syncBtn := widget.NewButton("Recalculează totaluri GL în XML", func() {
		oldD, oldC, newD, newC := d.SyncGLTotals(a.noms)
		d.RecordChange("Registru Jurnal", "Totaluri Declarate GL", "TotalDebit / TotalCredit",
			fmt.Sprintf("%.2f / %.2f", oldD, oldC),
			fmt.Sprintf("%.2f / %.2f", newD, newC),
			func() {
				d.GeneralLedger.DeclaredDebit = oldD
				d.GeneralLedger.DeclaredCredit = oldC
				if d.GeneralLedger.El != nil {
					d.GeneralLedger.El.SetChildText("TotalDebit", fmt.Sprintf("%.2f", oldD), nil, false)
					d.GeneralLedger.El.SetChildText("TotalCredit", fmt.Sprintf("%.2f", oldC), nil, false)
				}
			},
		)
		a.onDataChanged()
		dialog.ShowInformation("Totaluri GL sincronizate", "TotalDebit și TotalCredit din GeneralLedgerEntries au fost actualizate.", a.win)
	})

	auditBox := container.NewVBox()
	for _, chk := range d.Audit.Checks {
		c := chk
		icon := "✅"
		if c.Status == "warn" {
			icon = "⚠️"
		} else if c.Status == "error" {
			icon = "❌"
		}
		title := widget.NewLabelWithStyle(fmt.Sprintf("%s %s", icon, c.Title), fyne.TextAlignLeading, fyne.TextStyle{Bold: true})
		desc := widget.NewLabel(c.Desc)
		desc.Wrapping = fyne.TextWrapWord

		textBox := container.NewVBox(title, desc)
		if c.ActionView != "" {
			actBtn := widget.NewButton(c.ActionText, func() {
				if c.FilterKey == "unbalanced" {
					a.filterGLUnbalanced = true
				} else if c.FilterKey == "account" {
					a.filterGLLinesAcc = c.FilterVal
				} else if c.FilterKey == "q" {
					if c.ActionView == "sales" {
						a.filterSalesQ = c.FilterVal
					} else if c.ActionView == "purchases" {
						a.filterPurchQ = c.FilterVal
					}
				}
				a.setView(c.ActionView)
			})
			auditBox.Add(container.NewBorder(nil, nil, nil, actBtn, textBox))
		} else {
			auditBox.Add(textBox)
		}
		auditBox.Add(widget.NewSeparator())
	}

	auditStatus := "Toate verificările OK"
	if d.Audit.IssueCount > 0 {
		auditStatus = fmt.Sprintf("%d atenționări / erori", d.Audit.IssueCount)
	}
	auditCard := widget.NewCard(
		"Verificări Automate de Consistență & Nomenclatoare ANAF",
		auditStatus,
		container.NewVBox(container.NewHBox(syncBtn), widget.NewSeparator(), auditBox),
	)

	// Top Customers & Top Suppliers summaries
	type kv struct {
		Name string
		Val  float64
	}
	topPartners := func(invs []*saft.Invoice) []kv {
		m := make(map[string]float64)
		for _, inv := range invs {
			k := inv.PartnerName
			if k == "" {
				k = inv.PartnerID
			}
			m[k] += inv.Gross
		}
		res := make([]kv, 0, len(m))
		for k, v := range m {
			res = append(res, kv{Name: k, Val: v})
		}
		sort.Slice(res, func(i, j int) bool { return res[i].Val > res[j].Val })
		if len(res) > 8 {
			res = res[:8]
		}
		return res
	}

	renderTopList := func(items []kv) fyne.CanvasObject {
		if len(items) == 0 {
			return widget.NewLabel("Nu există date.")
		}
		vb := container.NewVBox()
		for i, it := range items {
			vb.Add(container.NewBorder(nil, nil,
				widget.NewLabel(fmt.Sprintf("%d. %s", i+1, it.Name)),
				widget.NewLabelWithStyle(fmtMoney(it.Val, cur), fyne.TextAlignTrailing, fyne.TextStyle{Bold: true}),
			))
		}
		return vb
	}

	topCustCard := widget.NewCard("Top 8 Clienți (Brut)", "", renderTopList(topPartners(sales.Invoices)))
	topSupCard := widget.NewCard("Top 8 Furnizori (Brut)", "", renderTopList(topPartners(purch.Invoices)))

	// Top Journals
	jSorted := make([]*saft.Journal, len(gl.Journals))
	copy(jSorted, gl.Journals)
	sort.Slice(jSorted, func(i, j int) bool { return jSorted[i].TotalDebit > jSorted[j].TotalDebit })
	if len(jSorted) > 8 {
		jSorted = jSorted[:8]
	}
	jItems := make([]kv, 0, len(jSorted))
	for _, j := range jSorted {
		jItems = append(jItems, kv{
			Name: fmt.Sprintf("%s — %s (%d note)", j.ID, j.Description, j.TxCount),
			Val:  j.TotalDebit,
		})
	}
	topJourCard := widget.NewCard("Top 8 Jurnale Contabile (Rulaj Debit)", "", renderTopList(jItems))

	disclaimerLbl := widget.NewLabel(EditDisclaimer)
	disclaimerLbl.Wrapping = fyne.TextWrapWord
	disclaimerCard := widget.NewCard(
		fmt.Sprintf("Atenție — Suport XML SAF-T ANAF: %s (v%s)", XMLSupportDate, XMLSchemaVersion),
		"Scopul editării directe XML",
		disclaimerLbl,
	)

	body := container.NewVBox(
		disclaimerCard,
		kpiGrid,
		auditCard,
		container.NewGridWithColumns(2, topCustCard, topSupCard),
		topJourCard,
	)
	a.setContent(container.NewVScroll(body))
}

func (a *App) renderHeader() {
	d := a.doc
	h := &d.Header
	c := &h.Company

	// Build entries with explicit Save Header button so edits are super reliable and atomic
	type fieldSpec struct {
		label string
		key   string
		val   string
		hint  string
		entry *widget.Entry
	}

	hcHint := ""
	if info, ok := a.noms.LookupHeaderComment(h.HeaderComment); ok {
		hcHint = "ANAF: " + info.DescRO
	}
	tbHint := ""
	if info, ok := a.noms.LookupTaxBasis(h.TaxAccountingBasis); ok {
		tbHint = "ANAF: " + info.DescRO
	}
	curHint := ""
	if info, ok := a.noms.LookupCurrency(h.Currency); ok {
		curHint = "ISO 4217: " + info.DescRO
	}
	regHint := ""
	if info, ok := a.noms.LookupRORegion(h.Region); ok {
		regHint = "Județ: " + info.DescRO
	}

	compFields := []*fieldSpec{
		{label: "Denumire Companie", key: "company.name", val: c.Name},
		{label: "CUI / Cod Înregistrare", key: "company.cui", val: c.CUI},
		{label: "Stradă", key: "company.addr.street", val: c.Street},
		{label: "Număr", key: "company.addr.streetNo", val: c.StreetNo},
		{label: "Oraș", key: "company.addr.city", val: c.City},
		{label: "Regiune / Județ", key: "company.addr.region", val: c.Region},
		{label: "Țară", key: "company.addr.country", val: c.Country},
		{label: "Prenume Contact", key: "company.firstName", val: c.FirstName},
		{label: "Nume Contact", key: "company.lastName", val: c.LastName},
		{label: "Telefon", key: "company.telephone", val: c.Telephone},
		{label: "Email", key: "company.email", val: c.Email},
		{label: "IBAN Principal", key: "company.iban", val: c.IBAN},
	}

	metaFields := []*fieldSpec{
		{label: "Început Perioadă", key: "periodStart", val: h.PeriodStart},
		{label: "Sfârșit Perioadă", key: "periodEnd", val: h.PeriodEnd},
		{label: "Data Generării", key: "dateCreated", val: h.DateCreated},
		{label: "Tip Declarație (HeaderComment)", key: "headerComment", val: h.HeaderComment, hint: hcHint},
		{label: "Bază Contabilă (TaxAccountingBasis)", key: "taxAccountingBasis", val: h.TaxAccountingBasis, hint: tbHint},
		{label: "Entitate Fiscală (TaxEntity)", key: "taxEntity", val: h.TaxEntity},
		{label: "Monedă Implicită", key: "currency", val: h.Currency, hint: curHint},
		{label: "Versiune SAF-T", key: "version", val: h.Version},
		{label: "Țară Audit", key: "country", val: h.Country},
		{label: "Regiune Audit", key: "region", val: h.Region, hint: regHint},
		{label: "Segment Index", key: "segmentIndex", val: h.SegmentIndex},
		{label: "Total Segmente", key: "totalSegments", val: h.TotalSegments},
		{label: "Software Company", key: "softwareCompany", val: h.SoftwareCompany},
		{label: "Software ID", key: "softwareId", val: h.SoftwareID},
		{label: "Software Version", key: "softwareVersion", val: h.SoftwareVersion},
	}

	buildForm := func(specs []*fieldSpec) *widget.Form {
		f := &widget.Form{}
		for _, s := range specs {
			e := widget.NewEntry()
			e.SetText(s.val)
			if !a.editMode {
				e.Disable()
			}
			s.entry = e
			if s.hint != "" {
				hl := widget.NewLabelWithStyle(s.hint, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})
				hl.Wrapping = fyne.TextWrapWord
				f.Append(s.label, container.NewVBox(e, hl))
			} else {
				f.Append(s.label, e)
			}
		}
		return f
	}

	compForm := buildForm(compFields)
	metaForm := buildForm(metaFields)

	applyBtn := widget.NewButton("Aplică modificările din Antet", func() {
		changed := 0
		applyList := func(specs []*fieldSpec) {
			for _, s := range specs {
				nv := strings.TrimSpace(s.entry.Text)
				if nv != s.val {
					oldV := s.val
					key := s.key
					d.UpdateHeaderField(key, nv, a.noms)
					d.RecordChange("Antet Declarație", "Header", s.label, oldV, nv, func() {
						d.UpdateHeaderField(key, oldV, a.noms)
					})
					s.val = nv
					changed++
				}
			}
		}
		applyList(compFields)
		applyList(metaFields)
		if changed > 0 {
			a.onDataChanged()
			dialog.ShowInformation("Antet actualizat", fmt.Sprintf("%d câmpuri au fost actualizate în XML.", changed), a.win)
		}
	})
	applyBtn.Importance = widget.HighImportance
	if !a.editMode {
		applyBtn.Disable()
	}

	content := container.NewVBox(
		container.NewHBox(applyBtn),
		container.NewGridWithColumns(2,
			widget.NewCard("Informații Companie", "", compForm),
			widget.NewCard("Metadate Declarație SAF-T D406", "", metaForm),
		),
	)
	a.setContent(container.NewVScroll(content))
}

func (a *App) renderChangelog() {
	d := a.doc
	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută în modificări (document, câmp, valoare)...")

	var filtered []saft.ChangeEntry
	refreshFilter := func() {
		q := strings.ToLower(strings.TrimSpace(qEntry.Text))
		filtered = filtered[:0]
		for _, c := range d.Changelog {
			if q == "" ||
				strings.Contains(strings.ToLower(c.Section), q) ||
				strings.Contains(strings.ToLower(c.Target), q) ||
				strings.Contains(strings.ToLower(c.Field), q) ||
				strings.Contains(strings.ToLower(c.OldValue), q) ||
				strings.Contains(strings.ToLower(c.NewValue), q) {
				filtered = append(filtered, c)
			}
		}
	}
	refreshFilter()

	headers := []string{"Ora", "Secțiune", "Element / Document", "Câmp", "Valoare Veche", "Valoare Nouă"}
	widths := []float32{80, 150, 220, 140, 200, 200}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(filtered) },
		func(row, col int) string {
			c := filtered[row]
			switch col {
			case 0:
				return c.Time
			case 1:
				return c.Section
			case 2:
				return c.Target
			case 3:
				return c.Field
			case 4:
				if c.OldValue == "" {
					return "(gol)"
				}
				return c.OldValue
			case 5:
				if c.NewValue == "" {
					return "(gol)"
				}
				return c.NewValue
			}
			return ""
		},
		func(row int) {
			c := filtered[row]
			dialog.ShowConfirm(
				"Anulare modificare",
				fmt.Sprintf("Revii la valoarea anterioară pentru %s · %s?\n%q → %q", c.Target, c.Field, c.NewValue, c.OldValue),
				func(ok bool) {
					if ok {
						d.UndoChange(c.ID, a.noms)
						a.onDataChanged()
					}
				},
				a.win,
			)
		},
	)

	qEntry.OnChanged = func(_ string) {
		refreshFilter()
		tbl.Refresh()
	}

	undoAllBtn := widget.NewButton("Anulează tot", func() {
		if len(d.Changelog) == 0 {
			return
		}
		dialog.ShowConfirm("Confirmare", "Anulezi toate modificările efectuate în această sesiune?", func(ok bool) {
			if ok {
				d.UndoAll(a.noms)
				a.onDataChanged()
			}
		}, a.win)
	})

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(filtered))
		for _, c := range filtered {
			rows = append(rows, []string{c.Time, c.Section, c.Target, c.Field, c.OldValue, c.NewValue})
		}
		a.exportCSV("changelog_saft.csv", headers, rows)
	})

	info := widget.NewLabel(fmt.Sprintf("Total modificări: %d (click pe un rând pentru a anula modificarea)", len(d.Changelog)))
	toolbar := container.NewBorder(nil, nil, nil, container.NewHBox(undoAllBtn, csvBtn), qEntry)
	top := container.NewVBox(toolbar, info, widget.NewSeparator())

	a.setContent(container.NewBorder(top, nil, nil, nil, tbl))
}

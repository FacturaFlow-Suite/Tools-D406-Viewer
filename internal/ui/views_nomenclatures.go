package ui

import (
	"fmt"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/container"
	"fyne.io/fyne/v2/dialog"
	"fyne.io/fyne/v2/widget"

	"FacturaFlow-Tools/D406-Viewer/internal/nomenclatures"
)

func (a *App) renderNomenclatures() {
	cats := a.noms.Catalogs()
	opts := make([]string, 0, len(cats))
	idByLabel := make(map[string]string, len(cats))
	for _, c := range cats {
		lbl := fmt.Sprintf("%s (%d)", c.Title, c.Count)
		opts = append(opts, lbl)
		idByLabel[lbl] = c.ID
	}

	catSelect := widget.NewSelect(opts, nil)
	if len(opts) > 0 {
		catSelect.Selected = opts[0]
	}

	qEntry := widget.NewEntry()
	qEntry.SetPlaceHolder("Caută după cod, descriere RO/EN, cotă...")
	statusLbl := widget.NewLabel("")

	var results []nomenclatures.Entry
	refresh := func() {
		catID := idByLabel[catSelect.Selected]
		results = a.noms.Search(catID, qEntry.Text)
		statusLbl.SetText(fmt.Sprintf("Sursă: %s (Schema %s) | Rezultate: %d (click pe un rând pentru detalii & copiere cod)",
			a.noms.Core.SourceFile, a.noms.Core.SchemaVersion, len(results)))
	}
	refresh()

	headers := []string{"Cod", "Descriere (RO)", "Descriere (EN) / Temei", "Detalii", "Stare"}
	widths := []float32{120, 400, 300, 200, 80}

	tbl := makeDataTable(
		headers, widths,
		func() int { return len(results) },
		func(row, col int) string {
			e := results[row]
			switch col {
			case 0:
				return e.Code
			case 1:
				return e.NameRO
			case 2:
				return e.NameEN
			case 3:
				return e.Extra
			case 4:
				return e.Status
			}
			return ""
		},
		func(row int) {
			e := results[row]
			msg := fmt.Sprintf("Cod: %s\n\nDescriere RO:\n%s", e.Code, e.NameRO)
			if e.NameEN != "" {
				msg += "\n\nDescriere EN / Temei:\n" + e.NameEN
			}
			if e.Extra != "" {
				msg += "\n\nDetalii: " + e.Extra
			}
			if e.Status != "" {
				msg += "\nStare: " + e.Status
			}
			lbl := widget.NewLabel(msg)
			lbl.Wrapping = fyne.TextWrapWord
			dlg := dialog.NewCustomConfirm("Detaliu Nomenclator ANAF", "Copiază Cod", "Închide", container.NewVScroll(lbl), func(copyCode bool) {
				if copyCode {
					a.win.Clipboard().SetContent(e.Code)
				}
			}, a.win)
			dlg.Resize(fyne.NewSize(560, 360))
			dlg.Show()
		},
	)

	catSelect.OnChanged = func(_ string) { refresh(); tbl.Refresh() }
	qEntry.OnChanged = func(_ string) { refresh(); tbl.Refresh() }

	csvBtn := widget.NewButton("Export CSV", func() {
		rows := make([][]string, 0, len(results))
		for _, e := range results {
			rows = append(rows, []string{e.Code, e.NameRO, e.NameEN, e.Extra, e.Status})
		}
		a.exportCSV("nomenclator_anaf.csv", headers, rows)
	})

	topControls := container.NewVBox(
		container.NewBorder(nil, nil, nil, csvBtn, catSelect),
		qEntry,
		statusLbl,
		widget.NewSeparator(),
	)
	a.setContent(container.NewBorder(topControls, nil, nil, nil, tbl))
}

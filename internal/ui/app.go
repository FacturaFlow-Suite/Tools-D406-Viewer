package ui

import (
	"encoding/csv"
	"fmt"
	"path/filepath"
	"strings"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/app"
	"fyne.io/fyne/v2/container"
	"fyne.io/fyne/v2/dialog"
	"fyne.io/fyne/v2/driver/desktop"
	"fyne.io/fyne/v2/storage"
	"fyne.io/fyne/v2/theme"
	"fyne.io/fyne/v2/widget"

	"FacturaFlow-Tools/D406-Viewer/internal/nomenclatures"
	"FacturaFlow-Tools/D406-Viewer/internal/saft"
)

const (
	// XMLSupportDate is the ANAF SAF-T D406 schema & nomenclature revision date supported by this build.
	XMLSupportDate   = "16.02.2026"
	XMLSchemaVersion = "4.1.16"
	// EditDisclaimer explains the intended scope of direct XML editing.
	EditDisclaimer = "Notă: Modificarea directă a fișierului XML nu reprezintă soluția completă de corecție contabilă; aceasta este destinată exclusiv testării unor ajustări punctuale atunci când DUKIntegrator afișează erori multiple care nu par să aibă sens. Corecțiile definitive trebuie efectuate în aplicația sursă de contabilitate/ERP."
)

// Config configures the native D406-Viewer application.
type Config struct {
	NoInteractive bool
	InitialFile   string
	OutputFile    string
	ReadOnly      bool
}

type treeBranch struct {
	id       string
	label    string
	children []treeLeaf
}

type treeLeaf struct {
	id    string
	label string
}

var navStructure = []treeBranch{
	{
		id:    "grp:overview",
		label: "Prezentare",
		children: []treeLeaf{
			{id: "dashboard", label: "Sumar & Audit"},
			{id: "header", label: "Antet Declarație"},
			{id: "changelog", label: "Istoric Modificări"},
		},
	},
	{
		id:    "grp:master",
		label: "MasterFiles (Nomenclatoare)",
		children: []treeLeaf{
			{id: "accounts", label: "Plan de Conturi"},
			{id: "customers", label: "Clienți"},
			{id: "suppliers", label: "Furnizori"},
			{id: "products", label: "Produse"},
			{id: "taxes", label: "Taxe & UM"},
			{id: "taxonomies", label: "Taxonomii"},
			{id: "analysis_moves", label: "Analiză & Tipuri Mișcări"},
			{id: "physical_stock", label: "Stocuri Fizice"},
			{id: "owners", label: "Proprietari"},
			{id: "assets", label: "Active (Imobilizări)"},
		},
	},
	{
		id:    "grp:accounting",
		label: "Contabilitate",
		children: []treeLeaf{
			{id: "gl-transactions", label: "Registru Jurnal"},
			{id: "gl-lines", label: "Linii Contabile"},
		},
	},
	{
		id:    "grp:docs",
		label: "Documente Sursă",
		children: []treeLeaf{
			{id: "sales", label: "Facturi Vânzare"},
			{id: "purchases", label: "Facturi Achiziție"},
			{id: "payments", label: "Plăți & Încasări"},
			{id: "stock-movements", label: "Mișcări de Bunuri"},
			{id: "asset-txs", label: "Tranzacții Active"},
		},
	},
	{
		id:    "grp:ref",
		label: "Referință ANAF",
		children: []treeLeaf{
			{id: "nomenclatures", label: "Nomenclatoare ANAF"},
		},
	},
}

type App struct {
	cfg      Config
	fyneApp  fyne.App
	win      fyne.Window
	noms     *nomenclatures.Store
	doc      *saft.Document

	view          string
	editMode      bool
	darkTheme     bool
	savedHeadID   int64
	savedEditLen  int

	// Filter states shared across re-renders
	filterGLUnbalanced bool
	filterGLLinesAcc   string
	filterSalesQ       string
	filterPurchQ       string

	// Topbar / Sidebar dynamic widgets
	pageTitleLabel *widget.Label
	companyLabel   *widget.Label
	periodLabel    *widget.Label
	fileLabel      *widget.Label
	editCounterBtn *widget.Button
	editModeBtn    *widget.Button
	saveBtn        *widget.Button
	saveAsBtn      *widget.Button
	contentWrap    *fyne.Container
	navTree        *widget.Tree
	navCounts      map[string]int
	navParentOf    map[string]string
	navSelecting   bool
}

var viewTitles = map[string]string{
	"dashboard":       "Sumar & Audit",
	"header":          "Antet Declarație (Header)",
	"changelog":       "Istoric Modificări (Changelog)",
	"accounts":        "Plan de Conturi",
	"customers":       "Clienți",
	"suppliers":       "Furnizori",
	"products":        "Produse",
	"taxes":           "Taxe & Unități de Măsură",
	"taxonomies":      "Taxonomii",
	"analysis_moves":  "Tipuri Analiză & Mișcări",
	"physical_stock":  "Stocuri Fizice (PhysicalStock)",
	"owners":          "Proprietari (Owners)",
	"assets":          "Active / Imobilizări (Assets)",
	"gl-transactions": "Registru Jurnal (Tranzacții)",
	"gl-lines":        "Linii Contabile (Registru Jurnal)",
	"sales":           "Facturi Vânzare",
	"purchases":       "Facturi Achiziție",
	"payments":        "Plăți & Încasări",
	"stock-movements": "Mișcări de Bunuri (MovementOfGoods)",
	"asset-txs":       "Tranzacții Active (AssetTransactions)",
	"nomenclatures":   "Nomenclatoare ANAF (16.02.2026)",
}

func Run(cfg Config) error {
	noms, err := nomenclatures.Default()
	if err != nil {
		return fmt.Errorf("eroare încărcare nomenclatoare ANAF: %w", err)
	}

	var initialDoc *saft.Document
	if cfg.InitialFile != "" {
		initialDoc, err = saft.LoadFile(cfg.InitialFile, noms)
		if err != nil {
			return fmt.Errorf("nu s-a putut încărca %q: %w", cfg.InitialFile, err)
		}
	} else if cfg.NoInteractive {
		return fmt.Errorf("modul --no-interactive necesită specificarea unui fișier XML SAF-T D406")
	}

	fa := app.NewWithID("ro.facturaflow.d406viewer")
	winTitle := "FacturaFlow — SAF-T D406 Viewer"
	if cfg.NoInteractive && initialDoc != nil {
		winTitle = fmt.Sprintf("SAF-T D406 — %s (Mod integrat)", initialDoc.FileName)
	}
	w := fa.NewWindow(winTitle)
	w.Resize(fyne.NewSize(1360, 860))

	a := &App{
		cfg:         cfg,
		fyneApp:     fa,
		win:         w,
		noms:        noms,
		doc:         initialDoc,
		view:        "dashboard",
		editMode:    !cfg.ReadOnly,
		navCounts:   make(map[string]int),
		navParentOf: make(map[string]string),
	}

	a.buildShell()

	// Drag-and-drop is enabled ONLY in interactive mode
	if !cfg.NoInteractive {
		w.SetOnDropped(func(_ fyne.Position, uris []fyne.URI) {
			if len(uris) == 0 {
				return
			}
			path := uris[0].Path()
			if path != "" {
				a.loadFilePath(path)
			}
		})
	}

	// Keyboard shortcuts (Cmd/Ctrl+S to save; Cmd/Ctrl+O to open in interactive mode)
	w.Canvas().AddShortcut(&desktop.CustomShortcut{KeyName: fyne.KeyS, Modifier: fyne.KeyModifierShortcutDefault}, func(_ fyne.Shortcut) {
		if a.doc != nil {
			a.saveCurrentXML()
		}
	})
	if !cfg.NoInteractive {
		w.Canvas().AddShortcut(&desktop.CustomShortcut{KeyName: fyne.KeyO, Modifier: fyne.KeyModifierShortcutDefault}, func(_ fyne.Shortcut) {
			a.openFileDialog()
		})
	}

	// Warn before closing only if there are unsaved changes
	w.SetCloseIntercept(func() {
		if a.isDirty() {
			d := dialog.NewConfirm(
				"Modificări nesalvate",
				fmt.Sprintf("Ai modificări nesalvate în %s. Vrei să salvezi înainte de închidere?", a.doc.FileName),
				func(save bool) {
					if save {
						if a.saveCurrentXML() {
							w.Close()
						}
					} else {
						w.Close()
					}
				},
				w,
			)
			d.SetConfirmText("Salvează și închide")
			d.SetDismissText("Închide fără salvare")
			d.Show()
			return
		}
		w.Close()
	})

	if a.doc != nil {
		a.updateBadges()
		a.updateTopbar()
		a.setView("dashboard")
	} else {
		a.renderEmptyState()
	}

	w.ShowAndRun()
	return nil
}

func (a *App) buildShell() {
	// Sidebar header
	brandTitle := widget.NewLabelWithStyle("D406 SAF-T Viewer", fyne.TextAlignLeading, fyne.TextStyle{Bold: true})
	a.periodLabel = widget.NewLabel("Niciun fișier încărcat")
	a.periodLabel.Wrapping = fyne.TextTruncate

	modeText := "Mod interactiv"
	if a.cfg.NoInteractive {
		modeText = "🔒 Mod integrat (fișier blocat)"
	}
	modeBadge := widget.NewLabelWithStyle(modeText, fyne.TextAlignLeading, fyne.TextStyle{Italic: true})
	xmlTag := widget.NewButton(fmt.Sprintf("🏷️ XML SAF-T: %s", XMLSupportDate), func() {
		a.setView("nomenclatures")
	})
	xmlTag.Importance = widget.LowImportance
	sidebarHeader := container.NewVBox(brandTitle, a.periodLabel, modeBadge, xmlTag, widget.NewSeparator())

	// Navigation tree
	rootChildren := make([]widget.TreeNodeID, 0, len(navStructure))
	branchChildren := make(map[widget.TreeNodeID][]widget.TreeNodeID, len(navStructure))
	nodeLabels := make(map[widget.TreeNodeID]string)

	for _, br := range navStructure {
		rootChildren = append(rootChildren, br.id)
		nodeLabels[br.id] = br.label
		kids := make([]widget.TreeNodeID, 0, len(br.children))
		for _, lf := range br.children {
			kids = append(kids, lf.id)
			nodeLabels[lf.id] = lf.label
			a.navParentOf[lf.id] = br.id
		}
		branchChildren[br.id] = kids
	}

	a.navTree = widget.NewTree(
		func(uid widget.TreeNodeID) []widget.TreeNodeID {
			if uid == "" {
				return rootChildren
			}
			return branchChildren[uid]
		},
		func(uid widget.TreeNodeID) bool {
			if uid == "" {
				return true
			}
			_, isBranch := branchChildren[uid]
			return isBranch
		},
		func(branch bool) fyne.CanvasObject {
			lbl := widget.NewLabel("Template")
			lbl.Truncation = fyne.TextTruncateEllipsis
			if branch {
				lbl.TextStyle = fyne.TextStyle{Bold: true}
			}
			return lbl
		},
		func(uid widget.TreeNodeID, branch bool, obj fyne.CanvasObject) {
			lbl := obj.(*widget.Label)
			base := nodeLabels[uid]
			if !branch {
				if cnt := a.navCounts[uid]; cnt > 0 {
					lbl.SetText(fmt.Sprintf("%s (%d)", base, cnt))
					return
				}
			}
			lbl.SetText(base)
		},
	)

	a.navTree.OnSelected = func(uid widget.TreeNodeID) {
		if a.navSelecting {
			return
		}
		if _, isBranch := branchChildren[uid]; isBranch {
			a.navTree.ToggleBranch(uid)
			a.navTree.UnselectAll()
			return
		}
		if a.doc == nil && uid != "nomenclatures" {
			a.navTree.UnselectAll()
			return
		}
		a.setView(uid)
	}
	a.navTree.OpenAllBranches()

	// Sidebar footer
	a.fileLabel = widget.NewLabel("Niciun fișier")
	a.fileLabel.Wrapping = fyne.TextTruncate

	footerItems := []fyne.CanvasObject{widget.NewSeparator(), a.fileLabel}
	if !a.cfg.NoInteractive {
		openBtn := widget.NewButtonWithIcon("Încarcă alt XML...", theme.FolderOpenIcon(), func() {
			a.openFileDialog()
		})
		footerItems = append(footerItems, openBtn)
	}
	sidebarFooter := container.NewVBox(footerItems...)

	sidebar := container.NewBorder(sidebarHeader, sidebarFooter, nil, nil, a.navTree)

	// Topbar
	a.pageTitleLabel = widget.NewLabelWithStyle("Sumar & Audit", fyne.TextAlignLeading, fyne.TextStyle{Bold: true})
	a.companyLabel = widget.NewLabel("")
	a.companyLabel.Wrapping = fyne.TextTruncate

	a.editCounterBtn = widget.NewButton("0 modificări", func() {
		if a.doc != nil {
			a.setView("changelog")
		}
	})
	a.editCounterBtn.Importance = widget.WarningImportance
	a.editCounterBtn.Hide()

	a.editModeBtn = widget.NewButton("Editare: ON", func() {
		a.editMode = !a.editMode
		a.updateTopbar()
		a.renderCurrentView()
	})
	a.editModeBtn.Hide()

	a.saveBtn = widget.NewButtonWithIcon("Salvează XML", theme.DocumentSaveIcon(), func() {
		a.saveCurrentXML()
	})
	a.saveBtn.Importance = widget.HighImportance
	a.saveBtn.Hide()

	a.saveAsBtn = widget.NewButton("Salvează ca...", func() {
		a.saveAsDialog()
	})
	a.saveAsBtn.Hide()

	themeBtn := widget.NewButton("Temă", func() {
		a.darkTheme = !a.darkTheme
		if a.darkTheme {
			a.fyneApp.Settings().SetTheme(theme.DarkTheme())
		} else {
			a.fyneApp.Settings().SetTheme(theme.LightTheme())
		}
	})

	legalBtn := widget.NewButton("Termeni & Licență", func() {
		a.showLegalDialog()
	})
	legalBtn.Importance = widget.LowImportance

	rightControls := container.NewHBox(a.editCounterBtn, a.editModeBtn, a.saveBtn)
	if !a.cfg.NoInteractive {
		rightControls.Add(a.saveAsBtn)
	}
	rightControls.Add(legalBtn)
	rightControls.Add(themeBtn)

	leftHeader := container.NewHBox(a.pageTitleLabel, widget.NewSeparator(), a.companyLabel)
	topbar := container.NewVBox(
		container.NewBorder(nil, nil, leftHeader, rightControls),
		widget.NewSeparator(),
	)

	a.contentWrap = container.NewStack()
	mainArea := container.NewBorder(topbar, nil, nil, nil, a.contentWrap)

	split := container.NewHSplit(sidebar, mainArea)
	split.Offset = 0.20

	a.win.SetContent(split)
}

func (a *App) setView(id string) {
	a.view = id
	if t, ok := viewTitles[id]; ok {
		a.pageTitleLabel.SetText(t)
	}
	if a.navTree != nil {
		if parent, ok := a.navParentOf[id]; ok {
			a.navTree.OpenBranch(parent)
		}
		a.navSelecting = true
		a.navTree.Select(id)
		a.navSelecting = false
	}
	a.renderCurrentView()
}

func (a *App) updateBadges() {
	if a.doc == nil {
		return
	}
	d := a.doc
	h := d.Header
	if h.PeriodStart != "" && h.PeriodEnd != "" {
		a.periodLabel.SetText(fmt.Sprintf("%s → %s", h.PeriodStart, h.PeriodEnd))
	} else if h.DateCreated != "" {
		a.periodLabel.SetText(h.DateCreated)
	} else {
		a.periodLabel.SetText("SAF-T D406")
	}

	a.fileLabel.SetText(d.FileName)
	a.companyLabel.SetText(fmt.Sprintf("%s (CUI: %s)", h.Company.Name, h.Company.CUI))

	setBadge := func(id string, count int) {
		a.navCounts[id] = count
	}

	setBadge("dashboard", d.Audit.IssueCount)
	setBadge("changelog", len(d.Changelog))
	setBadge("accounts", len(d.MasterFiles.Accounts))
	setBadge("customers", len(d.MasterFiles.Customers))
	setBadge("suppliers", len(d.MasterFiles.Suppliers))
	setBadge("products", len(d.MasterFiles.Products))
	setBadge("taxes", len(d.MasterFiles.Taxes)+len(d.MasterFiles.UOMs))
	setBadge("taxonomies", len(d.MasterFiles.Taxonomies))
	setBadge("analysis_moves", len(d.MasterFiles.AnalysisTypes)+len(d.MasterFiles.MovementTypes))
	setBadge("physical_stock", len(d.MasterFiles.PhysicalStock))
	setBadge("owners", len(d.MasterFiles.Owners))
	setBadge("assets", len(d.MasterFiles.Assets))
	setBadge("gl-transactions", len(d.GeneralLedger.Transactions))
	setBadge("gl-lines", len(d.GeneralLedger.Lines))
	setBadge("sales", len(d.SourceDocuments.SalesInvoices.Invoices))
	setBadge("purchases", len(d.SourceDocuments.PurchaseInvoices.Invoices))
	setBadge("payments", len(d.SourceDocuments.Payments.Payments))
	setBadge("stock-movements", len(d.SourceDocuments.MovementOfGoods.Movements))
	setBadge("asset-txs", len(d.SourceDocuments.AssetTransactions.Transactions))

	if a.navTree != nil {
		a.navTree.Refresh()
	}
}

func (a *App) updateTopbar() {
	if a.doc == nil {
		a.editCounterBtn.Hide()
		a.editModeBtn.Hide()
		a.saveBtn.Hide()
		a.saveAsBtn.Hide()
		return
	}
	a.editModeBtn.Show()
	a.saveBtn.Show()
	if !a.cfg.NoInteractive {
		a.saveAsBtn.Show()
	}

	if a.editMode {
		a.editModeBtn.SetText("Editare: ON")
		a.editModeBtn.Importance = widget.HighImportance
	} else {
		a.editModeBtn.SetText("Doar citire")
		a.editModeBtn.Importance = widget.MediumImportance
	}
	a.editModeBtn.Refresh()

	n := len(a.doc.Changelog)
	if n > 0 {
		label := "modificări"
		if n == 1 {
			label = "modificare"
		}
		a.editCounterBtn.SetText(fmt.Sprintf("%d %s", n, label))
		a.editCounterBtn.Show()
		a.saveBtn.SetText(fmt.Sprintf("Salvează XML (%d)", n))
	} else {
		a.editCounterBtn.Hide()
		a.saveBtn.SetText("Salvează XML")
	}
}

func (a *App) openFileDialog() {
	if a.cfg.NoInteractive {
		return
	}
	fd := dialog.NewFileOpen(func(rc fyne.URIReadCloser, err error) {
		if err != nil {
			dialog.ShowError(err, a.win)
			return
		}
		if rc == nil {
			return
		}
		path := rc.URI().Path()
		rc.Close()
		a.loadFilePath(path)
	}, a.win)
	fd.SetFilter(storage.NewExtensionFileFilter([]string{".xml", ".XML"}))
	fd.Resize(fyne.NewSize(900, 600))
	fd.Show()
}

func (a *App) loadFilePath(path string) {
	if a.cfg.NoInteractive {
		return
	}
	doc, err := saft.LoadFile(path, a.noms)
	if err != nil {
		dialog.ShowError(err, a.win)
		return
	}
	a.doc = doc
	a.markSaved()
	a.win.SetTitle(fmt.Sprintf("FacturaFlow — SAF-T D406 (%s)", doc.FileName))
	a.updateBadges()
	a.updateTopbar()
	a.setView("dashboard")
}

func (a *App) markSaved() {
	if a.doc == nil || len(a.doc.Changelog) == 0 {
		a.savedHeadID = 0
		a.savedEditLen = 0
		return
	}
	a.savedHeadID = a.doc.Changelog[0].ID
	a.savedEditLen = len(a.doc.Changelog)
}

func (a *App) isDirty() bool {
	if a.doc == nil {
		return false
	}
	curLen := len(a.doc.Changelog)
	var curHead int64
	if curLen > 0 {
		curHead = a.doc.Changelog[0].ID
	}
	return curLen != a.savedEditLen || curHead != a.savedHeadID
}

func (a *App) saveCurrentXML() bool {
	if a.doc == nil {
		return false
	}
	target := a.cfg.OutputFile
	if target == "" {
		target = a.doc.FilePath
	}
	if target == "" {
		a.saveAsDialog()
		return false
	}
	if err := a.doc.SaveToFile(target); err != nil {
		dialog.ShowError(err, a.win)
		return false
	}
	a.markSaved()
	a.updateTopbar()
	dialog.ShowInformation("Salvat", fmt.Sprintf("Fișierul XML a fost salvat cu succes:\n%s", target), a.win)
	return true
}

func (a *App) saveAsDialog() {
	if a.doc == nil || a.cfg.NoInteractive {
		return
	}
	fd := dialog.NewFileSave(func(wc fyne.URIWriteCloser, err error) {
		if err != nil {
			dialog.ShowError(err, a.win)
			return
		}
		if wc == nil {
			return
		}
		data := a.doc.Root.Serialize()
		_, werr := wc.Write(data)
		cerr := wc.Close()
		if werr != nil {
			dialog.ShowError(werr, a.win)
			return
		}
		if cerr != nil {
			dialog.ShowError(cerr, a.win)
			return
		}
		dialog.ShowInformation("Salvat", fmt.Sprintf("XML salvat în:\n%s", wc.URI().Path()), a.win)
	}, a.win)
	base := strings.TrimSuffix(a.doc.FileName, filepath.Ext(a.doc.FileName))
	fd.SetFileName(base + "_editat.xml")
	fd.Resize(fyne.NewSize(900, 600))
	fd.Show()
}

func (a *App) exportCSV(defaultName string, headers []string, rows [][]string) {
	fd := dialog.NewFileSave(func(wc fyne.URIWriteCloser, err error) {
		if err != nil {
			dialog.ShowError(err, a.win)
			return
		}
		if wc == nil {
			return
		}
		defer wc.Close()
		// UTF-8 BOM for Excel compatibility
		_, _ = wc.Write([]byte{0xEF, 0xBB, 0xBF})
		cw := csv.NewWriter(wc)
		_ = cw.Write(headers)
		for _, r := range rows {
			_ = cw.Write(r)
		}
		cw.Flush()
		if err := cw.Error(); err != nil {
			dialog.ShowError(err, a.win)
			return
		}
		dialog.ShowInformation("Export CSV", fmt.Sprintf("Export finalizat: %s", wc.URI().Path()), a.win)
	}, a.win)
	fd.SetFileName(defaultName)
	fd.Resize(fyne.NewSize(900, 600))
	fd.Show()
}

func (a *App) renderEmptyState() {
	title := widget.NewLabelWithStyle("Încarcă un fișier SAF-T D406 (.xml)", fyne.TextAlignCenter, fyne.TextStyle{Bold: true})
	sub := widget.NewLabel("Trage un fișier XML în fereastră sau apasă butonul de mai jos pentru analiză și editare locală.")
	sub.Alignment = fyne.TextAlignCenter

	openBtn := widget.NewButtonWithIcon("Selectează fișier XML", theme.FolderOpenIcon(), func() {
		a.openFileDialog()
	})
	openBtn.Importance = widget.HighImportance

	nomBtn := widget.NewButton(fmt.Sprintf("Explorează Nomenclatoare ANAF (%s)", XMLSupportDate), func() {
		a.setView("nomenclatures")
	})

	disclaimer := widget.NewLabelWithStyle(EditDisclaimer, fyne.TextAlignCenter, fyne.TextStyle{Italic: true})
	disclaimer.Wrapping = fyne.TextWrapWord
	disclaimerWrap := container.NewGridWrap(fyne.NewSize(680, 72), disclaimer)

	box := container.NewVBox(title, sub, container.NewCenter(container.NewHBox(openBtn, nomBtn)), widget.NewSeparator(), container.NewCenter(disclaimerWrap))
	a.setContent(container.NewCenter(box))
}

func (a *App) setContent(obj fyne.CanvasObject) {
	a.contentWrap.Objects = []fyne.CanvasObject{obj}
	a.contentWrap.Refresh()
}

func (a *App) renderCurrentView() {
	if a.view == "nomenclatures" {
		a.renderNomenclatures()
		return
	}
	if a.doc == nil {
		a.renderEmptyState()
		return
	}
	switch a.view {
	case "dashboard":
		a.renderDashboard()
	case "header":
		a.renderHeader()
	case "changelog":
		a.renderChangelog()
	case "accounts":
		a.renderAccounts()
	case "customers":
		a.renderPartners(true)
	case "suppliers":
		a.renderPartners(false)
	case "products":
		a.renderProducts()
	case "taxes":
		a.renderTaxes()
	case "taxonomies":
		a.renderTaxonomies()
	case "analysis_moves":
		a.renderAnalysisAndMovements()
	case "physical_stock":
		a.renderPhysicalStock()
	case "owners":
		a.renderOwners()
	case "assets":
		a.renderAssets()
	case "gl-transactions":
		a.renderGLTransactions()
	case "gl-lines":
		a.renderGLLines()
	case "sales":
		a.renderInvoices(true)
	case "purchases":
		a.renderInvoices(false)
	case "payments":
		a.renderPayments()
	case "stock-movements":
		a.renderStockMovements()
	case "asset-txs":
		a.renderAssetTransactions()
	}
}

func (a *App) onDataChanged() {
	a.updateBadges()
	a.updateTopbar()
	a.renderCurrentView()
}

// Reusable virtualized table helper
func makeDataTable(
	headers []string,
	colWidths []float32,
	rowCount func() int,
	cellText func(row, col int) string,
	onRowTap func(row int),
) *widget.Table {
	t := widget.NewTable(
		func() (int, int) {
			return rowCount(), len(headers)
		},
		func() fyne.CanvasObject {
			l := widget.NewLabel("template")
			l.Truncation = fyne.TextTruncateEllipsis
			return l
		},
		func(id widget.TableCellID, obj fyne.CanvasObject) {
			l := obj.(*widget.Label)
			l.SetText(cellText(id.Row, id.Col))
		},
	)
	t.ShowHeaderRow = true
	t.CreateHeader = func() fyne.CanvasObject {
		l := widget.NewLabelWithStyle("Header", fyne.TextAlignLeading, fyne.TextStyle{Bold: true})
		l.Truncation = fyne.TextTruncateEllipsis
		return l
	}
	t.UpdateHeader = func(id widget.TableCellID, obj fyne.CanvasObject) {
		l := obj.(*widget.Label)
		if id.Col >= 0 && id.Col < len(headers) {
			l.SetText(headers[id.Col])
		}
	}
	for i, w := range colWidths {
		t.SetColumnWidth(i, w)
	}
	if onRowTap != nil {
		t.OnSelected = func(id widget.TableCellID) {
			t.UnselectAll()
			if id.Row >= 0 && id.Row < rowCount() {
				onRowTap(id.Row)
			}
		}
	}
	return t
}

func fmtMoney(v float64, cur string) string {
	s := fmt.Sprintf("%.2f", v)
	if cur != "" {
		return s + " " + cur
	}
	return s
}

func fmtQty(v float64) string {
	return fmt.Sprintf("%.4f", v)
}

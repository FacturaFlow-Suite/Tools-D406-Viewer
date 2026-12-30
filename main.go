package main

import (
	"flag"
	"fmt"
	"os"

	"FacturaFlow-Tools/D406-Viewer/internal/ui"
)

// Version can be overridden at build time via -ldflags "-X main.Version=v1.0.0"
var Version = "dev"

func main() {
	noInteractive := flag.Bool("no-interactive", false, "Mod integrat (chemat din altă aplicație): blochează schimbarea fișierului XML, dar permite editarea și salvarea acestuia")
	filePath := flag.String("file", "", "Calea către fișierul XML SAF-T D406 de deschis")
	outputPath := flag.String("output", "", "Cale opțională de salvare pentru XML-ul modificat (implicit suprascrie fișierul deschis)")
	readOnly := flag.Bool("readonly", false, "Pornește aplicația cu editarea dezactivată inițial")
	showVersion := flag.Bool("version", false, "Afișează versiunea aplicației și data suportului de schemă XML SAF-T")

	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "FacturaFlow — SAF-T D406 Viewer & Editor (Native Go GUI) %s\n", Version)
		fmt.Fprintf(os.Stderr, "Suport schemă XML SAF-T ANAF: %s (v%s)\n\n", ui.XMLSupportDate, ui.XMLSchemaVersion)
		fmt.Fprintf(os.Stderr, "Utilizare:\n")
		fmt.Fprintf(os.Stderr, "  D406-Viewer [opțiuni] [fisier.xml]\n\n")
		fmt.Fprintf(os.Stderr, "Moduri:\n")
		fmt.Fprintf(os.Stderr, "  Mod interactiv (implicit): permite selectarea și schimbarea fișierului XML.\n")
		fmt.Fprintf(os.Stderr, "  Mod integrat (--no-interactive): necesită un fișier XML; nu permite schimbarea\n")
		fmt.Fprintf(os.Stderr, "    fișierului, dar permite editarea și salvarea acestuia.\n\n")
		fmt.Fprintf(os.Stderr, "Opțiuni:\n")
		flag.PrintDefaults()
	}

	flag.Parse()

	if *showVersion {
		fmt.Printf("D406-Viewer %s (Suport XML SAF-T ANAF: %s, v%s)\n", Version, ui.XMLSupportDate, ui.XMLSchemaVersion)
		return
	}

	targetFile := *filePath
	if targetFile == "" && flag.NArg() > 0 {
		targetFile = flag.Arg(0)
	}

	if *noInteractive && targetFile == "" {
		fmt.Fprintln(os.Stderr, "Eroare: --no-interactive necesită specificarea unui fișier XML (ex: D406-Viewer --no-interactive /cale/D406.xml)")
		os.Exit(2)
	}

	cfg := ui.Config{
		NoInteractive: *noInteractive,
		InitialFile:   targetFile,
		OutputFile:    *outputPath,
		ReadOnly:      *readOnly,
	}

	if err := ui.Run(cfg); err != nil {
		fmt.Fprintf(os.Stderr, "Eroare: %v\n", err)
		os.Exit(1)
	}
}

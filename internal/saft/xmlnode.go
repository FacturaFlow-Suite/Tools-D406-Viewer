package saft

import (
	"bytes"
	"encoding/xml"
	"fmt"
	"io"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

// XMLAttr represents an XML attribute preserving its exact prefix/name.
type XMLAttr struct {
	Name  string
	Value string
}

// XMLNode is a lossless, namespace-preserving XML DOM node.
type XMLNode struct {
	RawName   string // Exact qualified name as written (e.g. "nsSAFT:AccountID" or "AccountID")
	LocalName string // Local name without prefix (e.g. "AccountID")
	Prefix    string // Prefix without colon (e.g. "nsSAFT" or "")
	Attrs     []XMLAttr
	Text      string
	Children  []*XMLNode
	Parent    *XMLNode
}

// ParseXMLTree parses an XML byte slice into a lossless XMLNode tree.
func ParseXMLTree(raw []byte) (*XMLNode, error) {
	// Strip UTF-8 BOM if present
	raw = bytes.TrimPrefix(raw, []byte{0xEF, 0xBB, 0xBF})

	dec := xml.NewDecoder(bytes.NewReader(raw))
	dec.Strict = false

	// We track prefix mappings per scope by reading raw tokens via a custom pass
	// Actually xml.Decoder resolves Space to URI, losing prefix unless we capture xmlns attrs!
	// Let's preserve prefixes by tracking xmlns declarations in a stack.
	type nsFrame struct {
		uriToPrefix map[string]string
		defaultURI  string
	}
	var nsStack []nsFrame

	lookupPrefix := func(uri string) string {
		if uri == "" {
			return ""
		}
		for i := len(nsStack) - 1; i >= 0; i-- {
			if nsStack[i].defaultURI == uri {
				return ""
			}
			if p, ok := nsStack[i].uriToPrefix[uri]; ok {
				return p
			}
		}
		return ""
	}

	var root *XMLNode
	var stack []*XMLNode

	for {
		tok, err := dec.Token()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("eroare parsare XML: %w", err)
		}

		switch t := tok.(type) {
		case xml.StartElement:
			frame := nsFrame{uriToPrefix: make(map[string]string)}
			if len(nsStack) > 0 {
				frame.defaultURI = nsStack[len(nsStack)-1].defaultURI
			}
			var attrs []XMLAttr
			for _, a := range t.Attr {
				if a.Name.Space == "" && a.Name.Local == "xmlns" {
					frame.defaultURI = a.Value
					attrs = append(attrs, XMLAttr{Name: "xmlns", Value: a.Value})
				} else if a.Name.Space == "xmlns" {
					frame.uriToPrefix[a.Value] = a.Name.Local
					attrs = append(attrs, XMLAttr{Name: "xmlns:" + a.Name.Local, Value: a.Value})
				} else {
					attrs = append(attrs, XMLAttr{Name: a.Name.Local, Value: a.Value})
				}
			}
			nsStack = append(nsStack, frame)

			// Fix prefixed non-xmlns attributes (like xsi:schemaLocation)
			for i, a := range t.Attr {
				if a.Name.Space != "" && a.Name.Space != "xmlns" {
					p := lookupPrefix(a.Name.Space)
					if p != "" {
						attrs[i].Name = p + ":" + a.Name.Local
					}
				}
			}

			prefix := lookupPrefix(t.Name.Space)
			rawName := t.Name.Local
			if prefix != "" {
				rawName = prefix + ":" + t.Name.Local
			}

			node := &XMLNode{
				RawName:   rawName,
				LocalName: t.Name.Local,
				Prefix:    prefix,
				Attrs:     attrs,
			}

			if len(stack) == 0 {
				root = node
			} else {
				parent := stack[len(stack)-1]
				node.Parent = parent
				parent.Children = append(parent.Children, node)
			}
			stack = append(stack, node)

		case xml.CharData:
			if len(stack) > 0 {
				cur := stack[len(stack)-1]
				if len(cur.Children) == 0 {
					cur.Text += string(t)
				}
			}

		case xml.EndElement:
			if len(stack) > 0 {
				cur := stack[len(stack)-1]
				if len(cur.Children) > 0 {
					cur.Text = ""
				} else {
					cur.Text = strings.TrimSpace(cur.Text)
				}
				stack = stack[:len(stack)-1]
			}
			if len(nsStack) > 0 {
				nsStack = nsStack[:len(nsStack)-1]
			}
		}
	}

	if root == nil {
		return nil, fmt.Errorf("fișierul XML este gol sau nu are element rădăcină")
	}
	return root, nil
}

// Serialize writes the XMLNode tree back to pretty-printed UTF-8 XML.
func (n *XMLNode) Serialize() []byte {
	var buf bytes.Buffer
	buf.WriteString(`<?xml version="1.0" encoding="UTF-8"?>` + "\n")
	n.writeTo(&buf, 0)
	return buf.Bytes()
}

func (n *XMLNode) writeTo(buf *bytes.Buffer, depth int) {
	indent := strings.Repeat("  ", depth)
	buf.WriteString(indent)
	buf.WriteByte('<')
	buf.WriteString(n.RawName)
	for _, a := range n.Attrs {
		buf.WriteByte(' ')
		buf.WriteString(a.Name)
		buf.WriteString(`="`)
		xml.EscapeText(buf, []byte(a.Value))
		buf.WriteByte('"')
	}

	if len(n.Children) == 0 && n.Text == "" {
		buf.WriteString("/>\n")
		return
	}

	buf.WriteByte('>')
	if len(n.Children) == 0 {
		xml.EscapeText(buf, []byte(n.Text))
		buf.WriteString("</")
		buf.WriteString(n.RawName)
		buf.WriteString(">\n")
		return
	}

	buf.WriteByte('\n')
	for _, c := range n.Children {
		c.writeTo(buf, depth+1)
	}
	buf.WriteString(indent)
	buf.WriteString("</")
	buf.WriteString(n.RawName)
	buf.WriteString(">\n")
}

// AtomicWriteFile writes data to a temporary file in the same directory and renames it,
// preserving existing file permissions (or defaulting to 0644 for new files).
func AtomicWriteFile(path string, data []byte) error {
	perm := os.FileMode(0644)
	if info, err := os.Stat(path); err == nil {
		perm = info.Mode().Perm()
	}

	dir := filepath.Dir(path)
	tmp, err := os.CreateTemp(dir, ".d406-save-*.tmp")
	if err != nil {
		return err
	}
	tmpPath := tmp.Name()
	if err := tmp.Chmod(perm); err != nil {
		tmp.Close()
		os.Remove(tmpPath)
		return err
	}
	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		os.Remove(tmpPath)
		return err
	}
	if err := tmp.Sync(); err != nil {
		tmp.Close()
		os.Remove(tmpPath)
		return err
	}
	if err := tmp.Close(); err != nil {
		os.Remove(tmpPath)
		return err
	}
	return os.Rename(tmpPath, path)
}

// DOM query and mutation helpers

func (n *XMLNode) Child(localName string) *XMLNode {
	if n == nil {
		return nil
	}
	for _, c := range n.Children {
		if c.LocalName == localName {
			return c
		}
	}
	return nil
}

func (n *XMLNode) ChildrenNamed(localName string) []*XMLNode {
	if n == nil {
		return nil
	}
	var out []*XMLNode
	for _, c := range n.Children {
		if localName == "" || c.LocalName == localName {
			out = append(out, c)
		}
	}
	return out
}

func (n *XMLNode) ChildText(localName string) string {
	c := n.Child(localName)
	if c == nil {
		return ""
	}
	return strings.TrimSpace(c.Text)
}

func (n *XMLNode) ChildFloat(localName string) float64 {
	s := n.ChildText(localName)
	if s == "" {
		return 0
	}
	v, err := strconv.ParseFloat(s, 64)
	if err != nil || math.IsNaN(v) || math.IsInf(v, 0) {
		return 0
	}
	return v
}

func (n *XMLNode) ChildInt(localName string) int {
	s := n.ChildText(localName)
	if s == "" {
		return 0
	}
	v, err := strconv.Atoi(s)
	if err != nil {
		return 0
	}
	return v
}

func (n *XMLNode) newChildLike(localName string) *XMLNode {
	rawName := localName
	if n.Prefix != "" {
		rawName = n.Prefix + ":" + localName
	}
	return &XMLNode{
		RawName:   rawName,
		LocalName: localName,
		Prefix:    n.Prefix,
		Parent:    n,
	}
}

func (n *XMLNode) insertOrdered(child *XMLNode, order []string) {
	child.Parent = n
	if len(order) > 0 {
		idx := indexOf(order, child.LocalName)
		if idx >= 0 {
			for i, existing := range n.Children {
				eIdx := indexOf(order, existing.LocalName)
				if eIdx >= 0 && eIdx > idx {
					n.Children = append(n.Children, nil)
					copy(n.Children[i+1:], n.Children[i:])
					n.Children[i] = child
					return
				}
			}
		}
	}
	n.Children = append(n.Children, child)
}

func (n *XMLNode) EnsureChild(localName string, order []string) *XMLNode {
	if n == nil {
		return nil
	}
	if existing := n.Child(localName); existing != nil {
		return existing
	}
	c := n.newChildLike(localName)
	n.insertOrdered(c, order)
	return c
}

func (n *XMLNode) RemoveChild(localName string) {
	if n == nil {
		return
	}
	for i, c := range n.Children {
		if c.LocalName == localName {
			n.Children = append(n.Children[:i], n.Children[i+1:]...)
			return
		}
	}
}

func (n *XMLNode) SetChildText(localName, value string, order []string, removeIfEmpty bool) {
	if n == nil {
		return
	}
	val := strings.TrimSpace(value)
	if val == "" && removeIfEmpty {
		n.RemoveChild(localName)
		return
	}
	c := n.EnsureChild(localName, order)
	c.Text = val
}

func (n *XMLNode) SetAmountWrapper(wrapperName string, amount float64, currency string, order []string, removeIfZero bool) {
	if n == nil {
		return
	}
	if removeIfZero && math.Abs(amount) < 0.0001 {
		n.RemoveChild(wrapperName)
		return
	}
	wrap := n.EnsureChild(wrapperName, order)
	amtOrder := []string{"Amount", "CurrencyCode", "CurrencyAmount", "ExchangeRate"}
	wrap.SetChildText("Amount", fmt.Sprintf("%.2f", amount), amtOrder, false)
	if wrap.Child("CurrencyCode") == nil {
		cur := currency
		if cur == "" {
			cur = "RON"
		}
		wrap.SetChildText("CurrencyCode", cur, amtOrder, false)
	}
	wrap.SetChildText("CurrencyAmount", fmt.Sprintf("%.2f", amount), amtOrder, false)
}

func indexOf(list []string, target string) int {
	for i, s := range list {
		if s == target {
			return i
		}
	}
	return -1
}

func Round2(v float64) float64 {
	return math.Round(v*100) / 100
}

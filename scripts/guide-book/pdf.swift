// pdf.swift page.html out.pdf : prints every <section class="sheet"> as one A4 page and adds the table of contents as bookmarks.
import WebKit
import AppKit
import PDFKit
let a = NSApplication.shared; a.setActivationPolicy(.prohibited)
let size = NSSize(width: 794, height: 1123)
let w = WKWebView(frame: NSRect(origin: .zero, size: size))
let win = NSWindow(contentRect: w.frame, styleMask: [.borderless], backing: .buffered, defer: false); win.contentView = w; win.setFrameOrigin(NSPoint(x: -5000, y: -5000)); win.orderBack(nil)
let page = URL(fileURLWithPath: CommandLine.arguments[1]), out = URL(fileURLWithPath: CommandLine.arguments[2])
class D: NSObject, WKNavigationDelegate {
  func webView(_ v: WKWebView, didFinish n: WKNavigation!) { Task { @MainActor in
    do {
      let r = try await v.callAsyncJavaScript("return await window.lay()", arguments: [:], in: nil, contentWorld: .page) as! [String: Any]
      let count = r["pages"] as! Int, marks = r["marks"] as! [[String: Any]]
      win.setContentSize(NSSize(width: size.width, height: size.height * Double(count))); w.frame = NSRect(x: 0, y: 0, width: size.width, height: size.height * Double(count)); try await Task.sleep(nanoseconds: 1_500_000_000)
      let doc = PDFDocument()
      for i in 0..<count { let c = WKPDFConfiguration(); c.rect = CGRect(x: 0, y: size.height * Double(i), width: size.width, height: size.height); /* the first drawing can miss a picture that is still being decoded */ _ = try await v.pdf(configuration: c); try await Task.sleep(nanoseconds: 150_000_000); let d = try await v.pdf(configuration: c); if let p = PDFDocument(data: d)?.page(at: 0) { doc.insert(p, at: doc.pageCount) } }
      let root = PDFOutline(); var chapter: PDFOutline? = nil
      for m in marks { let o = PDFOutline(); o.label = m["name"] as? String; if let p = doc.page(at: m["page"] as! Int) { o.destination = PDFDestination(page: p, at: CGPoint(x: 0, y: p.bounds(for: .mediaBox).height)) }; if m["top"] as? Bool == true { root.insertChild(o, at: root.numberOfChildren); chapter = o; o.isOpen = false } else { (chapter ?? root).insertChild(o, at: (chapter ?? root).numberOfChildren) } }
      doc.outlineRoot = root; doc.documentAttributes = [PDFDocumentAttribute.titleAttribute: r["title"] as! String, PDFDocumentAttribute.creatorAttribute: "KEO Studio"]
      print(doc.write(to: out) ? "\(count) pages" : "could not write")
    } catch { print("error", error) }
    exit(0) } }
}
let d = D(); w.navigationDelegate = d; w.loadFileURL(page, allowingReadAccessTo: URL(fileURLWithPath: "/")); a.run()

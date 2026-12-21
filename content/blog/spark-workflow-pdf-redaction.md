---
title: How a German public sector tool tries to redact PDFs
subtitle: A look inside the redaction module of the open-source project SPARK Workflow.
description: An analysis of the German public sector PDF redaction module of SPARK Workflow.
date: 2026-12-21
---

On March 27, 2026, the German Federal Ministry for Digital Transformation and Government
Modernisation (BMDS) pushed the first commit to the
[SPARK Workflow project](https://gitlab.opencode.de/bmds/planungs-und-genehmigungsbeschleunigung/spark-workflow)
on the openCode GitLab instance. Some months later, I happened to read a
[blog post](https://stefan.bloggt.es/2026/05/was-ist-eigentlich-die-spark-plattform/) (in German),
where the author Stefan Kaufmann wrote that he was irritated not to find any public analysis about
that open-source project yet. Since I was working intensively on the development of the FOSS PDF
preflight engine [trykklar](https://trykklar.org) at the time, I started to look at the
[PDF redaction module](https://gitlab.opencode.de/bmds/planungs-und-genehmigungsbeschleunigung/spark-workflow/-/tree/main/05-modulcluster/modul-anonymisierung),
since I know how hard it is to get it right.

![Logo of SPARK Workflow (see the [original reference](https://gitlab.opencode.de/bmds/planungs-und-genehmigungsbeschleunigung/spark-workflow/-/blob/28f6c5b6f2b6db388b1faad45f9222c78c2d9a72/SPARK-Logo.png)).](spark-workflow-logo.webp "SPARK Workflow logo.")

To be honest, part of me wishes I hadn't looked inside. It was the first time I had looked into an
open-source public sector project. I started my analysis because I know the PDF specification
[ISO 32000-1](https://pdfa.org/resource/iso-32000-1) and felt some responsibility for the people who
directly or indirectly trust a public sector redaction module.

In the next section, I write about the first contact with the BMDS, the redaction approach of SPARK
Workflow and the problems we discussed in an online meeting; after that, I explain how PDF redaction
should be done. In the end I try to describe my thoughts about the whole process.

## The cordial exchange with the BMDS

On September 4, 2026, I wrote an email in German to spark@bmds.bund.de about my first findings:

> Subject: Kritischer Bug im Schwärzungsmodul
>
> Hallo zusammen,
>
> bei meiner Analyse von Spark Workflow habe ich bei der redact_pdf Funktion im Modul Anonymisierung
> gravierende Fehler bei der Manipulation der PDF Dokumente gefunden, sodass im Regelfall die PII
> relevanten Daten im exportierten PDF Dokument weiterhin verweilen und somit auslesbar bleiben. Die
> betroffenen Seitenobjekte befinden sich zwar nicht mehr im PageTree, werden aber weiterhin u.a.
> über /Root/Outlines referenziert.
>
> Da es sich um ein Thema mit Datenschutzbezug handelt, würde ich die Details gerne vertraulich
> weitergeben.
>
> An wen kann ich mich wenden? Dann würde ich meinen Report / Repository zur Demonstration mit der
> entsprechenden Person besprechen.
>
> Beste Grüße
>
> Markus Unkel

What am I talking about? Line 10 in the code snippet below is very dangerous.

```python numbers
# commit sha: 19a86b138cb9a2393da0996100f5bcf30f805225 
# 05-modulcluster/modul-anonymisierung/src/services/redactor.py

# Phase 2: Assemble final PDF — replace rasterized pages, keep originals
assembled_path = tmpdir_path / "assembled.pdf"
with pikepdf.open(BytesIO(pdf_data)) as original_pdf:
    for page_num, img_path in sorted(rasterized_pages.items()):
        img_pdf_bytes = img2pdf.convert(str(img_path))
        with pikepdf.open(BytesIO(img_pdf_bytes)) as img_pdf:
            original_pdf.pages[page_num] = img_pdf.pages[0]
    original_pdf.save(assembled_path)
```

The intention behind this is to replace the PII (Personally Identifiable Information) containing
page with a 'redacted' page (we ignore for now that the 'redacted' page is an image rendering and we
are losing the original non PII relevant page content operators). The new 'redacted' page is now
referenced by the page tree entry of the original page entry. So far so good.

The problem: the original page object still lies in the document. See the scenarios in Table 1
below, what is happening with this object after saving the PDF.

| Scenario                                                                                                                                               | State of the original PII containing page object after saving                                              |
| ------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| No pdf object references the original page object                                                                                                      | Removed, when saved with an option like 'remove unreferenced objects' (some tools are doing it by default) |
| Original page object is referenced by e.g. /Root/Outlines (responsible for Bookmarks in PDF viewers), /Root/StructTreeRoot, link annotations and so on | Stays in the document                                                                                      |

Table: Original PII containing page object after saving

That is the reason why the email subject started with 'Critical bug'. For example, Word for Windows
tags PDFs by default, such that we have the scenario of having a /Root/StructTreeRoot object
containing references to the original PII containing page.

On September 10, 2026, I received a reply from the BMDS (I don't share the content here). What I can
say is that I didn't expect such a fast, friendly and cooperative response. The fix commit,
mentioned in their reply email, can be found
[on the openCode instance](https://gitlab.opencode.de/bmds/planungs-und-genehmigungsbeschleunigung/spark-workflow/-/commit/8de0db98b4027fe05cbb142dc7d3555d8a7bc9ff).

In my reply (see below) I point out a regression caused by the fix commit.

> Subject: Re: [EXTERN] Kritischer Bug im Schwärzungsmodul
>
> [...]
>
> vielen Dank für die Rückmeldung und die schnelle Bearbeitung.
>
> [...]
>
> An einem Gespräch mit dem Entwicklerteam nehme ich gerne teil.
>
> Der Fix Commit 8de0db98 sorgt tatsächlich für eine Regression, sodass Formularfelder in nicht
> redacted Pages verloren gehen können.
>
> Es gibt zwei weitere Punkte, sodass z.B. PII Informationen in Formular Feldern nicht erkannt und
> beim Rastern gar nicht einbezogen werden. Im Weiteren gibt es Fälle, wo eine PDF Seite in einem
> PDF Viewer sichtbare PII Texte beinhaltet und diese niemals detected werden. Die PDF ISO
> Spezifikationen 32000-1/2 sind sehr umfassend und komplex, sodass es solche kritischen Fehler sehr
> schnell passieren können.
>
> [...]
>
> Gerne können Sie mich unter "Markus Unkel" nennen.
>
> Beste Grüße
>
> Markus Unkel

Some days later I found myself in an online meeting with some responsible persons of the SPARK
Workflow project.

Before going to the problems discussed with the team, a little context on how SPARK Workflow redacts
PDFs is provided in the next section.

## How SPARK Workflow redacts a PDF

In the latest version v0.3.1 the redaction contains the following steps:

1. Extract text: PDFium reads the text of each page. If no text is present in a page content stream,
   OCR is used.
2. Identify information to remove: this is done via Presidio and, if enabled, some LLM search.
3. Remove: Each page containing PII data gets replaced by a 150 dpi rendering image (detail here: it
   is not always dots per inch since the page /UserUnit is ignored) of the original page, where
   black rectangles are drawn on it, where PII data was detected. An invisible text layer is added
   on top via OCRmyPDF.
4. Clean up:
   - Document level: metadata, attachments, annotations and form fields are removed
   - If at least one page is redacted: bookmarks and tags of the whole document are removed
5. Check: The redaction module stops if it finds old page objects with content, metadata,
   attachments, annotations or form fields. There is no double-check whether the PII is redacted.

tldr: the redaction approach damages / destroys the original structure of the document like
accessibility features and replaces the page content with primitive objects.

## Redaction problems discussed in an online meeting

In short:

- In September 2026
- Very kind people from the BMDS and different service providers
- I talked about the following list of problems with the recent redaction approach and
  implementation in SPARK Workflow:

1. In the code snippet below in line 31 accessibility tags, bookmarks, link destinations and form
   fields are removed from the whole document after redaction, introduced with the BMDS fix commit.

```python numbers
# tag: v0.3.1 
# 05-modulcluster/modul-anonymisierung/src/services/redactor.py
# [...]
_UNSAFE_CATALOG_KEYS = (
    "/Outlines",
    "/Names",
    "/Dests",
    "/OpenAction",
    "/AA",
    "/StructTreeRoot",
    "/Threads",
    "/AcroForm",
)
# [...]
def redact_pdf(
    pdf_data: bytes,
    page_matched_values: dict[int, set[str]],
    *,
    dpi: int = 150,
    margin: float = cfg.REDACTION_MARGIN_PTS,
) -> tuple[bytes, int]:
    # [...]
    # Phase 2: Assemble final PDF — replace rasterized pages, keep originals
    assembled_path = tmpdir_path / "assembled.pdf"
    with pikepdf.open(BytesIO(pdf_data)) as original_pdf:
        for page_num, img_path in sorted(rasterized_pages.items()):
            img_pdf_bytes = img2pdf.convert(str(img_path))
            with pikepdf.open(BytesIO(img_pdf_bytes)) as img_pdf:
                original_pdf.pages[page_num] = img_pdf.pages[0]

        _drop_stale_page_content(original_pdf)
        original_pdf.save(assembled_path)
    # [...]
# [...]
def _drop_stale_page_content(pdf: pikepdf.Pdf) -> None:
    # [...]
    for key in _UNSAFE_CATALOG_KEYS:
        if key in pdf.Root:
            del pdf.Root[key]
    # [...]
```

2. Redacted pages that are rotated have black rectangle 'redactions' in the wrong places on the
   rendered page image. On line 20 the pdfium text page returns coordinates in the unrotated page
   space. Line 21 uses the page height of the rotated page. On line 29 the page renderer returns the
   image of the rotated page. So redaction only works out for unrotated pages. The same positioning
   problem occurs on pages with a shifted CropBox.

```python numbers
# tag: v0.3.1 
# 05-modulcluster/modul-anonymisierung/src/services/redactor.py
# [...]
def redact_pdf(
    pdf_data: bytes,
    page_matched_values: dict[int, set[str]],
    *,
    dpi: int = 150,
    margin: float = cfg.REDACTION_MARGIN_PTS,
) -> tuple[bytes, int]:
    # [...]
    # Phase 1: Search, render, and black out PII pages
    doc = pdfium.PdfDocument(pdf_data)
    try:
        for page_num, matched_values in sorted(page_matched_values.items()):
            if not matched_values:
                continue

            page = doc[page_num]
            textpage = page.get_textpage()
            page_height = page.get_height()

            rects, values_found = _search_page_for_values(textpage, matched_values, margin)
            textpage.close()

            if rects:
                total_matches += values_found

                bitmap = page.render(scale=scale)
                img = bitmap.to_pil()

                _blackout_rects(img, rects, scale, page_height)

                img_path = tmpdir_path / f"page_{page_num}.jpg"
                img.save(img_path, "JPEG", quality=85, dpi=(dpi, dpi))
                img.close()
                rasterized_pages[page_num] = img_path

            page.close()
    finally:
        doc.close()
    # [...]
```

3. Pdfium does not extract text after a Form XObject depth above 40 (see in line 16, where the
   content parser is doing an early return). The redactor should take this into account.

```cpp numbers
// https://pdfium.googlesource.com/pdfium
// core/fpdfapi/page/cpdf_streamcontentparser.cpp
// [...]
constexpr int kMaxFormLevel = 40;
// [...]
uint32_t CPDF_StreamContentParser::Parse(
    pdfium::span<const uint8_t> pData,
    uint32_t start_offset,
    uint32_t max_cost,
    const std::vector<uint32_t>& stream_start_offsets) {
  // [...]
  pdfium::span<const uint8_t> pDataStart = pData.subspan(start_offset);
  start_parse_offset_ = start_offset;
  if (recursion_state_->parsed_set.size() > kMaxFormLevel ||
      pdfium::Contains(recursion_state_->parsed_set, pDataStart.data())) {
    return fxcrt::CollectionSize<uint32_t>(pDataStart);
  } 
  // [...]
}
```

4. Pdfium does not extract text in tiling patterns.

```cpp
// https://pdfium.googlesource.com/pdfium
// core/fpdftext/cpdf_textpage.cpp

void CPDF_TextPage::ProcessObject() {
  // [...]
  textline_dir_ = FindTextlineFlowOrientation();
  for (auto it = page_->begin(); it != page_->end(); ++it) {
    CPDF_PageObject* page_obj = it->get();
    if (!page_obj->IsActive()) {
      continue;
    }

    if (page_obj->IsText()) {
      ProcessTextObject(page_obj->AsText(), CFX_Matrix(), page_, it);
    } else if (page_obj->IsForm()) {
      ProcessFormObject(page_obj->AsForm(), CFX_Matrix());
    }
  }
  // [...]
}
```

5. Values in interactive form fields are not taken into account for PII detection.
6. Page /UserUnit is ignored when rendering the 'redacted' page and not copied to the new page such
   that the physical size information is lost.
7. Many different PDF libraries used. They all come with different defaults when traversing through
   content and saving.

To summarize, the quality of the PDF redaction strategy is better than naive black rectangle
knockouts that leave the underlying content stream untouched, but it doesn't yet meet what I would
expect in the public sector.

I also pointed out that the whole project should handle the processing of PDF documents more
seriously since the PDF ISO 32000-1/2 specifications are complex and a public sector project must
have a clear understanding of what level of PDF conformance it is aiming for.

## Silence

Since the meeting (3 months ago), the issues we discussed have not yet been resolved. I told one
person from the meeting two times that the bugs still exist and, as a freelance software engineer, I
could fix them. Nothing happened.

## How to redact a PDF

Writing about what is bad practice is easy, so I will explain in this section some simple best
practice methods on PDF redaction.

Let's assume that the PDF redaction has one goal: remove specific information from the whole
document.

This requires the following logical steps:

1. Extract all information
2. Identify information to remove
3. Remove specified information

### Step 1: Extract all information

- Document level: Go through all ISO 32000-1/2 relevant objects on document level, like the info
  dictionary, XMP metadata, PieceInfo (used by applications for private data), bookmarks, named
  destinations, comments, form values, actual text and alt in tags, attachments, thumbnails and
  optional content (OCG, OCMD).
- Pages:
  - Text: Traverse through all content containing objects (with no oc visibility evaluation in order
    to read all operators), starting with the page content stream and then into nested Form
    XObjects, Tiling Patterns, Type 3 character and soft mask group content streams; while
    traversing collect the text positionings of all characters (see
    [trykklar content walker](https://github.com/trykklar/trykklar/blob/main/trykklar/src/walker.rs),
    how to traverse through all operators on pages, form xobject and tiling patterns). The tricky
    part is the positional joining of the characters to have one text.
  - Colorspaces: go through the resource dictionaries while traversing (see above) and look at the
    information of all colorspace variants that can contain any information to be considered for a
    redaction, e.g. the colorant names in a DeviceN colorspace or just the plain name of a
    separation.
- OCR:
  - Per OCG: This is not straightforward to define, I would render the page OCG-wise. This captures
    all 'layers' with their images and outlined characters.
  - Per image: additionally per image to capture hidden ones

### Step 2: Identify information to remove

For all of the information, we now identify the information to redact and store the operators and
locations to redact.

### Step 3: Remove specified information

- Pages:
  - Text operators: Remove the specified characters from the text operators and fill the gap with a
    rounded kerning number, such that the exact width of the redacted part is not revealed.
  - Remove all graphics objects with a painted bbox outside the CropBox.
  - Remove all path operators of outlined characters at the redaction locations
  - Redact the image data at the redaction locations
  - Remove hidden objects that are fully covered by an opaque and non-overprinting graphics object
    above (above = later painted in the content stream)
  - Colorspaces: rename the specified fields on the different colorspace dictionaries.
- Font cleanup: Go through all text operators and see which characters are not used anymore but
  defined in ToUnicode, Widths, encoding and the glyphs. Otherwise one could see which characters
  were used before the redaction.
- Document level:
  - Replace or remove the specified information on all objects mentioned in step 1.
  - Remove all references to deleted or replaced objects.

After that, save the PDF by rewriting the complete document; finally repeat steps 1 and 2 to
double-check that no relevant information is lying in the document anymore.

When doing all these steps, it is important to know what the underlying PDF library is doing;
otherwise you will never know about hidden defaults and abstractions, like PDFium's Form XObjects
limit discussed above.

## Conclusion

The people from BMDS and service providers I met online were friendly, and the first reported bug
was fixed within days. Unfortunately, that quick fix introduced further problems. Three months after
the meeting where I presented all these topics, neither the new problems nor the other critical bugs
have been solved.

In this blog post I kept the tone as technical as possible, since I am aware of the political and
business dimension when one starts thinking about why such a prominently advertised BMDS project
isn't doing PDF redaction right. A module like this should be developed and reviewed by someone who
knows the PDF specification.

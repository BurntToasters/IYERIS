# Native PDF Preview and Quick Look failure inventory

Written before the fixture generator and E2E cases.

1. Fixture files escape the private profile, mutate bytes, or launch an external desktop app.
2. A malformed or encrypted PDF is shown as a successful blank page or crashes the shell.
3. A source above the configured byte limit is fully read, or a huge page allocates an unbounded raster.
4. Page count, zero-based backend index, one-based UI counter, or navigation boundaries disagree.
5. Crop boxes or page rotation shift the raster without applying the same transform to extracted text.
6. Distinct vector colors, raster dimensions, or page aspect ratio are lost during rendering or display.
7. Text extraction is missing, reordered, inaccessible, unselectable, or placed away from its rendered glyphs.
8. Fit, zoom steps, 50/300 percent limits, or scroll geometry diverge between Preview and Quick Look.
9. Keyboard activation fails to navigate, zoom, or scroll, or Quick Look focus escapes to the shell.
10. Preview and Quick Look share page/zoom state or one surface changes when the other navigates.
11. A slow render completes after file switch or dismissal, displays stale content, hangs the app, or leaves workers active.
12. Invalid, protected, oversize, or oversized-dimension status is hidden, ambiguous, or inaccessible.
13. Rune normalizes selectable text runs to accessible labels, so a test that requires a literal `text` role can reject correct rendered/selectable spans.
14. Preview's short fixed panel clips an unscaled first page, hiding real lower-page pixels while Quick Look fits the same page.
15. Fixture timing can send the second boundary-navigation input before page two has completed, leaving the test on page two instead of proving page-three limits.
16. PDF errors can bypass the PDF viewer in Preview or suppress the viewer status in Quick Look, hiding the PDF-specific error surface.
17. Opening Quick Look by clicking the selected row can close Preview; modal accessibility also intentionally omits the background Preview tree.
18. Replacing a PDF page removes the focused viewport while a render is pending, so repeated keyboard navigation or zoom is lost or reaches global window zoom.
19. At explicit zoom, the page is mis-scaled, paints beyond the viewport clip, or a scroll cannot reveal pixels hidden below the viewport.
20. Selecting a folder or a non-single selection during a slow PDF render leaves stale PDF state or a worker that blocks the next Preview.
21. A new PDF selected before the old worker finishes stays on old content or is overwritten by a stale completion.

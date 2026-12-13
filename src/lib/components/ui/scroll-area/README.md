# Scroll area

The wrapper uses Bits UI Scroll Area and the application's theme tokens. It fills its parent's width and height, so the parent must constrain its height. It defaults to vertical scrolling and `type="auto"`, showing the scrollbar whenever content overflows.

From a file in `src`:

```svelte
<script lang="ts">
  import { ScrollArea } from "./lib/components/ui/scroll-area";
</script>

<div style="height: 20rem; min-height: 0;">
  <ScrollArea label="Available options">
    <!-- Scrollable content -->
  </ScrollArea>
</div>
```

Use `orientation="horizontal"` or `"both"` for other axes. Bits root props such as `dir`, `type`, `scrollHideDelay`, styles, and event handlers pass through. `ref` binds the root; `viewportRef` binds the native scrolling element. `viewportProps` accepts viewport attributes and handlers, including `aria-labelledby`, `aria-describedby`, classes, and `onscroll`.

The viewport is a named region and is skipped in the Tab order by default. Wheel and touch scrolling remain available; focused controls can also scroll into view. If a scroll area contains no focusable controls and needs direct keyboard scrolling, opt in with `viewportProps={{ tabindex: 0 }}`. Give it a specific `label` or use `viewportProps={{ "aria-labelledby": "heading-id" }}`. Scrollbars are pointer controls hidden from the accessibility tree.

The application keeps its titlebar outside this area and scrolls only the main content. Manual verification should include a short window with overflowing content, keyboard focus and scrolling, drag-and-drop near the scroll limits, and light/dark/system themes. No application, build, test, or typecheck commands were run for this change.

"""Native window input fixtures. No AppKit, Metal, or pixel expectations."""
from dataclasses import dataclass
from typing import Optional, Tuple

from native_preview_pixels import pixels, ppm


REPLACEMENT_SIZE = (197, 93)


@dataclass(frozen=True)
class CropScenario:
    actions: Tuple[str, ...]
    rejected_open: Optional[str]

    def session_events(self):
        # Open and Save are local. A staged truncated file consumes its Space
        # with a no-frame ack, not a dispatch or an early session termination.
        events = ["open", "initial"]
        refused_seq = None
        for action in self.actions:
            if action == self.rejected_open:
                refused_seq = len(events)
            elif action != "save" and not action.startswith("open:"):
                events.append(action)
        events.append("close")
        if self.rejected_open:
            assert refused_seq is not None and events[refused_seq] == " :49"
        return events, refused_seq


def crop_scenario(work, edits, *, reject=False):
    if edits not in ("G", "GF", "FG") or (reject and edits != "FG"):
        raise ValueError("only F then G can exercise document replacement")
    filters = [{"G": "G:5", "F": "F:3"}[key] for key in edits]
    reopen = edits == "FG"
    rejected_open = None
    actions = [
        # Capture (17,34), then change the live filter and pan away before applying.
        "C:8", "2:19", "3:20", "5:23", "8:28", "stage-selection",
        *filters, "1:18", f"export:{work / 'live.ppm'}", "save", " :49", "save",
        f"export:{work / 'absent.ppm'}", "U:32", "save", " :49", "save",
        # Open stages only. Until Space both Save and C/Export must see the old document.
        *([f"open:{work / 'saved-3.ppm'}", "save"] if reopen else []),
        "C:8", f"export:{work / 'nested.ppm'}",
    ]
    if reopen:
        actions.extend([
            "Z:6", " :49", "save", "C:8", f"export:{work / 'reloaded.ppm'}",
            # Return from the export selection to full view before editing.
            "Z:6", "F:3", "save", " :49", "save",
        ])
        if reject:
            # A valid header and complete selection rows are insufficient:
            # only the last byte of a different 160x120 document is missing.
            short = work / "short.ppm"
            short.write_bytes(ppm(160, 120, pixels(160, 120))[:-1])
            rejected_open = f"open:{short}"
            actions.extend([
                "C:8", "2:19", f"export:{work / 'before-refusal.ppm'}",
                rejected_open, "save", " :49", "save", f"export:{work / 'after-refusal.ppm'}",
                "Z:6",
            ])
        width, height = REPLACEMENT_SIZE
        complete = work / "complete.ppm"
        complete.write_bytes(ppm(width, height, pixels(width, height)))
        actions.extend([
            "U:32", "save", " :49", "save",
            "C:8", f"export:{work / 'restored.ppm'}",
            # Staging cannot replace the current frame or its raw selection.
            f"open:{complete}", "save", f"export:{work / 'pending-replacement.ppm'}",
            "Z:6", " :49", "save", f"export:{work / 'stale-selection.ppm'}",
            "C:8", f"export:{work / 'new-center.ppm'}",
            # Capture the new document's center, then move both live axes.
            "stage-selection", "2:19", "4:21", f"export:{work / 'new-live.ppm'}",
            "save", " :49", "save", f"export:{work / 'applied-selection.ppm'}",
            "C:8", f"export:{work / 'new-nested.ppm'}",
            # Leave the live selection before applying the captured rows again.
            "stage-selection", "Z:6", f"export:{work / 'pending-nested.ppm'}",
            "save", " :49", "save", f"export:{work / 'applied-nested.ppm'}",
            "C:8", f"export:{work / 'inner-center.ppm'}",
        ])
    return CropScenario(tuple(actions), rejected_open)

import { Blend, Diamond, Film, Layers, LayoutTemplate, Move3d, Music2, Palette, PlugZap, Shapes, SquareStack, Type, Wand2, type LucideIcon } from "lucide-react";
import type { Tab } from "./store";
/** The panels on the left, in their usual order. */
export const TABS: [Tab, string, LucideIcon][] = [["media", "Media", Film], ["audio", "Audio", Music2], ["text", "Text", Type], ["elements", "Elements", Shapes], ["effects", "Effects", Wand2], ["filters", "Filters", Blend], ["transitions", "Transitions", SquareStack], ["colour", "Colour", Palette], ["layers", "Layers", Layers], ["motion", "Motion", Move3d], ["keyframes", "Keyframes", Diamond], ["templates", "Templates", LayoutTemplate], ["ai", "KEO MCP", PlugZap]];

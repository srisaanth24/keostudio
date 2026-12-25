export * from "./store";
/** Slider drags on one property merge into one undo step. */
export const call_edit_key = (clip: string, path: string, frame: number) => `${clip}:${path}:${frame}`;

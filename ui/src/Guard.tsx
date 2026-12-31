import { Component, type ReactNode } from "react";

/** For what has no guard of its own: a pop-up window that fails is closed, and a window that cannot be drawn can be opened again. The project is untouched. */
export class Guard extends Component<{ children: ReactNode; fail?: () => void }, { bad: boolean }> {
  state = { bad: false };
  static getDerivedStateFromError() { return { bad: true }; }
  componentDidCatch(e: unknown) { console.error("A part of the window stopped", e); if (this.props.fail) { this.props.fail(); this.setState({ bad: false }); } }
  render() {
    if (!this.state.bad) return this.props.children; if (this.props.fail) return null;
    return <div className="empty" role="alert"><strong>KEO Studio could not draw this window</strong><p>Your project is safe.</p><button type="button" className="btn" onClick={() => location.reload()}>Open it again</button></div>;
  }
}

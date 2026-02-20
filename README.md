# Key Tester WebUI

A beautiful, multi-tool web application built with React, TypeScript, and Vite. It features a premium Apple-inspired WWDC 2025 "Liquid Glass" design aesthetic (frosted glass panels, deep blur, dynamic adaptive shadows) and supports full Dark Mode.

Currently, this application includes two core tools:
1. **Reaction Timer:** Test your reaction speed with varying delays, configurable input modes (Mouse, Spacebar, Any), and a history tracker.
2. **Keyboard Integrity Tester:** A real-time visual checker with a full Tenkeyless (TKL) layout to quickly confirm which keys are registering.

---

## 🚀 Getting Started

### Prerequisites

Make sure you have [Node.js](https://nodejs.org/) installed on your machine (v16+ recommended).

### Installation

1. Clone this repository or download the source code.
2. Navigate to the project directory in your terminal:
   ```bash
   cd key-tester
   ```
3. Install the dependencies via npm:
   ```bash
   npm install
   ```

### Running the Application (Development)

To start the local development server, run:
```bash
npm run dev
```
Open [http://localhost:5173](http://localhost:5173) (or the URL provided in the terminal) in your browser to view the application.

### Building for Production

To create an optimized production build, run:
```bash
npm run build
```
This will compile the TypeScript, bundle the application, and output the static files into the `dist/` directory. You can preview the production build using `npm run preview`.

---

## 🎨 Features & Highlights

- **Liquid Glass UI:** Impeccable modern aesthetics leveraging heavy CSS blurring (`backdrop-filter`) and inset drop-shadows rather than classic borders.
- **Dark Mode Support:** Adapts natively to your OS preferences or can be toggled manually via the sun/moon icon.
- **State-based Router:** Fast, lightweight internal routing without relying on external routing libraries.
- **Responsive Layout:** Works seamlessly across different window sizes.

Enjoy testing your reactions and your hardware!

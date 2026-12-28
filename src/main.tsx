import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ErrorBoundary, ToastProvider } from "./ui";
import { UpdateProvider } from "./UpdateProvider";
import GlobalUpdateDialog from "./UpdateDialog";

const bootstrap = async () => {
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    await import("./devMock");
  }

  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <ToastProvider>
        <UpdateProvider>
          <ErrorBoundary>
            <App />
          </ErrorBoundary>
          <GlobalUpdateDialog />
        </UpdateProvider>
      </ToastProvider>
    </React.StrictMode>,
  );
};

void bootstrap();
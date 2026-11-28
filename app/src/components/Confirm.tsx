import { ReactNode, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { TriangleAlert } from "lucide-react";
import { Button } from "./ui";
import { useT } from "../i18n";

interface Request {
  title: string;
  message: ReactNode;
  /** Libellé du bouton de validation (verbe court). */
  confirm?: string;
  danger?: boolean;
  resolve: (ok: boolean) => void;
}

let show: ((r: Request) => void) | null = null;

/**
 * Demande une confirmation dans une boîte au thème de l'app (remplace `ask()` du plugin dialog,
 * qui ouvre une boîte Windows avec son d'alerte). Entrée valide, Échap annule.
 */
export function confirm(opts: Omit<Request, "resolve">): Promise<boolean> {
  return new Promise((resolve) => {
    if (!show) return resolve(window.confirm(String(opts.message)));
    show({ ...opts, resolve });
  });
}

/** À monter une fois à la racine. */
export function ConfirmHost() {
  const t = useT();
  const [req, setReq] = useState<Request | null>(null);

  useEffect(() => {
    show = setReq;
    return () => {
      show = null;
    };
  }, []);

  const close = (ok: boolean) => {
    req?.resolve(ok);
    setReq(null);
  };

  useEffect(() => {
    if (!req) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close(false);
      else if (e.key === "Enter") close(true);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [req]); // eslint-disable-line react-hooks/exhaustive-deps

  return createPortal(
    <AnimatePresence>
      {req && (
        <motion.div
          key="confirm"
          className="fixed inset-0 z-[100] grid place-items-center bg-black/50 p-4 backdrop-blur-sm"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onMouseDown={(e) => e.target === e.currentTarget && close(false)}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-label={req.title}
            className="w-full max-w-sm rounded-2xl border border-line bg-panel/95 p-5 shadow-2xl backdrop-blur"
            initial={{ opacity: 0, scale: 0.94, y: 8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96 }}
            transition={{ type: "spring", stiffness: 420, damping: 30 }}
          >
            <div className="flex gap-3">
              {req.danger && (
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-red-500/15 text-red-300">
                  <TriangleAlert size={18} />
                </span>
              )}
              <div className="min-w-0">
                <h2 className="text-sm font-semibold text-fg">{req.title}</h2>
                <div className="mt-1 text-sm text-muted">{req.message}</div>
              </div>
            </div>
            <div className="mt-5 flex justify-end gap-2">
              <Button variant="ghost" onClick={() => close(false)}>
                {t("sessions.ui.cancel")}
              </Button>
              <Button variant={req.danger ? "danger" : "primary"} onClick={() => close(true)} autoFocus>
                {req.confirm ?? t("sessions.ui.confirm")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

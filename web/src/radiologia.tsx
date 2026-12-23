import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter, Navigate, NavLink, Outlet, Route, Routes } from "react-router";
import { cx } from "@/utils/cx";
import type { Area } from "./api/tipos";
import { Radiologia, SECCIONES } from "./pantallas/Radiologia";
import "./tokens.css";
import "./styles/globals.css";

/** La app de escritorio atiende una sola área: Radiología. */
const AREA: Area = { id: 1, nombre: "Radiología", tipo: "radiologia", permiso: "editar" };

function pestana(activa: boolean) {
  return cx(
    "flex shrink-0 items-center gap-1.5 border-b-2 text-sm font-medium whitespace-nowrap outline-focus-ring focus-visible:outline-2 focus-visible:-outline-offset-2",
    activa ? "border-fg-primary text-primary" : "border-transparent text-tertiary hover:text-primary",
  );
}

function Marco() {
  return (
    <div className="flex h-dvh flex-col bg-secondary">
      <a className="saltar" href="#contenido">Saltar al contenido</a>
      <header className="flex min-h-12 shrink-0 items-stretch gap-6 overflow-x-auto border-b border-secondary bg-primary px-4 sm:px-6" data-no-imprimir>
        <div className="flex shrink-0 items-center gap-2.5">
          <span className="text-md font-semibold text-primary">An</span>
          <span className="border-l border-secondary pl-2.5 text-sm text-tertiary">Radiología</span>
        </div>
        <nav aria-label="Secciones" className="flex min-w-0 items-stretch gap-5 overflow-x-auto">
          {SECCIONES.map(([label, ruta]) => (
            <NavLink key={ruta} to={`/radiologia/${ruta}`} className={({ isActive }) => pestana(isActive)}>
              {label}
            </NavLink>
          ))}
        </nav>
      </header>
      <main id="contenido" tabIndex={-1} className="min-w-0 flex-1 overflow-auto px-4 pt-4 pb-6 outline-none sm:px-6 sm:pt-5 sm:pb-10">
        <Outlet context={AREA} />
      </main>
    </div>
  );
}

createRoot(document.getElementById("raiz")!).render(
  <StrictMode>
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Navigate to="/radiologia/resumen" replace />} />
        <Route element={<Marco />}>
          <Route path="/radiologia" element={<Navigate to="resumen" replace />} />
          <Route path="/radiologia/:seccion" element={<Radiologia />} />
        </Route>
        <Route path="*" element={<Navigate to="/radiologia/resumen" replace />} />
      </Routes>
    </BrowserRouter>
  </StrictMode>,
);

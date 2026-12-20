import React, { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';

interface ResponsiveContextValue {
  isMobile: boolean;
  isDesktop: boolean;
  hasSidePanel: boolean;
}

const MOBILE_BREAKPOINT = 768;
const SIDE_PANEL_QUERY = '(min-width: 80rem)';

const ResponsiveContext = createContext<ResponsiveContextValue | undefined>(undefined);

export function ResponsiveProvider({ children }: { children: ReactNode }): React.ReactElement {
  const [isMobile, setIsMobile] = useState<boolean>(
    () => typeof window !== 'undefined' && window.innerWidth < MOBILE_BREAKPOINT,
  );
  const [hasSidePanel, setHasSidePanel] = useState<boolean>(
    () => typeof window !== 'undefined' && window.matchMedia(SIDE_PANEL_QUERY).matches,
  );

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const mobileQuery = window.matchMedia(`(max-width: ${MOBILE_BREAKPOINT - 1}px)`);
    const sideQuery = window.matchMedia(SIDE_PANEL_QUERY);

    const onMobile = (e: MediaQueryListEvent) => setIsMobile(e.matches);
    const onSide = (e: MediaQueryListEvent) => setHasSidePanel(e.matches);

    setIsMobile(mobileQuery.matches);
    setHasSidePanel(sideQuery.matches);

    mobileQuery.addEventListener('change', onMobile);
    sideQuery.addEventListener('change', onSide);
    return () => {
      mobileQuery.removeEventListener('change', onMobile);
      sideQuery.removeEventListener('change', onSide);
    };
  }, []);

  const value = useMemo<ResponsiveContextValue>(
    () => ({ isMobile, isDesktop: !isMobile, hasSidePanel }),
    [isMobile, hasSidePanel],
  );

  return <ResponsiveContext.Provider value={value}>{children}</ResponsiveContext.Provider>;
}

export function useResponsive(): ResponsiveContextValue {
  const ctx = useContext(ResponsiveContext);
  if (!ctx) throw new Error('useResponsive must be used within ResponsiveProvider');
  return ctx;
}

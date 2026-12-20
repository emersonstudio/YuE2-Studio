import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it, vi } from 'vitest';
import { Dialog, PrimaryButton, Switch, Tabs } from './index';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe('Studio UI kit', () => {
  it('renders PrimaryButton and handles clicks', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const onClick = vi.fn();

    const root = createRoot(container);
    act(() => {
      root.render(<PrimaryButton onClick={onClick}>Save</PrimaryButton>);
    });

    const button = container.querySelector('button')!;
    expect(button.textContent).toBe('Save');
    act(() => {
      button.click();
    });
    expect(onClick).toHaveBeenCalledTimes(1);

    act(() => root.unmount());
    container.remove();
  });

  it('toggles Switch with aria-checked state', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const onChange = vi.fn();

    const root = createRoot(container);
    act(() => {
      root.render(<Switch checked={false} onChange={onChange} label="Enable feature" />);
    });

    const toggle = container.querySelector('[role="switch"]') as HTMLButtonElement;
    expect(toggle.getAttribute('aria-checked')).toBe('false');
    act(() => {
      toggle.click();
    });
    expect(onChange).toHaveBeenCalledWith(true);

    act(() => root.unmount());
    container.remove();
  });

  it('navigates Tabs with ArrowRight keyboard input', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const onChange = vi.fn();

    const root = createRoot(container);
    act(() => {
      root.render(
        <Tabs
          value="first"
          onChange={onChange}
          label="Demo"
          options={[
            { value: 'first', label: 'First' },
            { value: 'second', label: 'Second' },
          ]}
        />,
      );
    });

    const firstTab = container.querySelector('[role="tab"]') as HTMLButtonElement;
    act(() => {
      firstTab.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    });
    expect(onChange).toHaveBeenCalledWith('second');

    act(() => root.unmount());
    container.remove();
  });

  it('closes Dialog on Escape key', () => {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const onClose = vi.fn();

    const root = createRoot(container);
    act(() => {
      root.render(
        <Dialog title="Preferences" closeLabel="Close" onClose={onClose}>
          <div>Body</div>
        </Dialog>,
      );
    });

    act(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);

    act(() => root.unmount());
    container.remove();
  });
});

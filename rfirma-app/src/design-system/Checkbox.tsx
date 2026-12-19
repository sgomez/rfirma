//! La casilla del sistema de diseño sobre `Checkbox` de react-aria: una caja pintada a la medida del rol de texto, con su etiqueta al lado o solo como nombre accesible.

import { Checkbox as AriaCheckbox } from "react-aria-components";
import { classNames } from "./classNames";
import { Icon } from "./icons";
import "./Checkbox.css";

export type CheckboxTextRole = "caption" | "body" | "ui";

interface CheckboxProps {
  label: string;
  /** La etiqueta no se ve y queda solo como nombre accesible: la casilla de una fila que ya se nombra. */
  labelHidden?: boolean;
  checked: boolean;
  /** Ni marcada ni desmarcada: una parte de lo que agrupa está marcada. */
  indeterminate?: boolean;
  /** El rol tipográfico de la etiqueta; la casilla mide 1 em de ese rol. */
  textRole?: CheckboxTextRole;
  disabled?: boolean;
  className?: string;
  onChange: (checked: boolean) => void;
}

const ROLE_CLASS: Record<CheckboxTextRole, string> = {
  caption: "rf-caption",
  body: "rf-body",
  ui: "checkbox--ui",
};

export function Checkbox({
  label,
  labelHidden = false,
  checked,
  indeterminate = false,
  textRole = "body",
  disabled = false,
  className,
  onChange,
}: CheckboxProps) {
  return (
    <AriaCheckbox
      aria-label={labelHidden ? label : undefined}
      isSelected={checked}
      isIndeterminate={indeterminate}
      isDisabled={disabled}
      onChange={onChange}
      className={classNames("checkbox", ROLE_CLASS[textRole], className)}
    >
      {({ isSelected, isIndeterminate }) => (
        <>
          <span className="checkbox__box">
            {isSelected && !isIndeterminate && <Icon name="done" size="0.85em" strokeWidth={3} />}
          </span>
          {!labelHidden && label}
        </>
      )}
    </AriaCheckbox>
  );
}

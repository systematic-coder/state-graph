use super::*;

pub fn edit(_state: &Editing, input: &Edit) -> Result<EditingEdit, EditingEditRefusal> {
    Ok(EditingEdit::Editing(Editing {
        text: input.text.clone(),
    }))
}

pub fn send(state: &Editing, _input: &Send) -> Result<EditingSend, EditingSendRefusal> {
    if state.text.is_empty() {
        return Err(EditingSendRefusal::Empty);
    }
    Ok(EditingSend::Sending(Sending {
        text: state.text.clone(),
    }))
}

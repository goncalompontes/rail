use std::io::Write;

use super::super::ir::*;

pub fn render_event_handler(handler: &EventTrigger, w: &mut impl Write) -> std::io::Result<()> {
    writeln!(w)?;
    match handler {
        EventTrigger::OnChange { vpin } => writeln!(w, "ONCHANGE({})", vpin)?,
        EventTrigger::OnButton { vpin } => writeln!(w, "ONBUTTON({})", vpin)?,
        EventTrigger::OnClose { turnout_id } => writeln!(w, "ONCLOSE({})", turnout_id)?,
        EventTrigger::OnThrow { turnout_id } => writeln!(w, "ONTHROW({})", turnout_id)?,
        EventTrigger::OnRed { signal_id } => writeln!(w, "ONRED({})", signal_id)?,
        EventTrigger::OnAmber { signal_id } => writeln!(w, "ONAMBER({})", signal_id)?,
        EventTrigger::OnGreen { signal_id } => writeln!(w, "ONGREEN({})", signal_id)?,
        EventTrigger::OnSensor { vpin } => writeln!(w, "ONSENSOR({})", vpin)?,
        EventTrigger::OnActivate { addr, subaddr } => writeln!(w, "ONACTIVATE({}, {})", addr, subaddr)?,
        EventTrigger::OnDeactivate { addr, subaddr } => writeln!(w, "ONDEACTIVATE({}, {})", addr, subaddr)?,
        EventTrigger::OnTime { minute_of_day } => writeln!(w, "ONTIME({})", minute_of_day)?,
        EventTrigger::OnClockTime { hours, minutes } => writeln!(w, "ONCLOCKTIME({}, {})", hours, minutes)?,
        EventTrigger::OnClockMins { minutes } => writeln!(w, "ONCLOCKMINS({})", minutes)?,
        EventTrigger::OnBitmap { vpin } => writeln!(w, "ONBITMAP({})", vpin)?,
        EventTrigger::OnBlockEnter { block_id } => writeln!(w, "ONBLOCKENTER({})", block_id)?,
        EventTrigger::OnBlockExit { block_id } => writeln!(w, "ONBLOCKEXIT({})", block_id)?,
        EventTrigger::OnRotate { turntable_id } => writeln!(w, "ONROTATE({})", turntable_id)?,
        EventTrigger::OnLcc { sender, event } => writeln!(w, "ONLCC({}, {})", sender, event)?,
        EventTrigger::OnRailSyncOn => writeln!(w, "ONRAILSYNCON")?,
        EventTrigger::OnRailSyncOff => writeln!(w, "ONRAILSYNCOFF")?,
        EventTrigger::OnAccOn { event_id } => writeln!(w, "ONACCON({})", event_id)?,
        EventTrigger::OnAccOff { event_id } => writeln!(w, "ONACCOFF({})", event_id)?,
        EventTrigger::OnOverload { track_id } => writeln!(w, "ONOVERLOAD({})", track_id)?,
    }
    // Event handlers don't have a body in the current lowering —
    // this is a placeholder that emits DONE to close the block.
    writeln!(w, "  // TODO: handler body")?;
    writeln!(w, "DONE")?;
    Ok(())
}

// Fetched from https://dcc-ex.com/exrail/examples.html (2026-07-22).
// A collection of 18 distinct EXRAIL examples from DCC-EX's own
// documentation, kept verbatim here for provenance — Rail doesn't parse
// EXRAIL, this is reference material for hand-converting to equivalent
// .rail source (see loco-core/tests/exrail_examples.rs).

// 1. Turn Track Power On at Startup (Version 5)
AUTOSTART
 SETLOCO(9999)
 SPEED(0)
DONE

// 2. Sample Roster Entries
ROSTER(0,"Default","Lights/Bell/*Horn/F3/F4/F5/F6/F7/F8/F9/10/F11/F12/F13/F14/F15/F16/F17/F18/F19/F20/F21/F22/F23/F24/F25/F26/27/F28/F29/F30/F31")
ROSTER(3,"Eng 3", "F0/F1/*F2/*F3/F4/F5/F6/F7/Mute/F9//")
ROSTER(1224,"PE 1224","")
ROSTER(1225,"PE 1225","Lights/Bell/*Whistle/*Whistle2/Steam/On-Time/FX6 Bell Whistle/Dim Light/Mute")
ROSTER(4468,"LNER 4468","//Snd On/*Whistle/*Whistle2/Brake/F5 Drain/Coal Shvl/Guard-Squeal/Loaded/Coastng/Injector/Shunt-Door ~Opn-Cls/Couplng/BrakeVlv/Sfty Vlv/Shunting/BrkSql Off/No Momentm/Aux3/Fade Out/F22 Res/F23/Res//Aux 5/Aux6/Aux7/Aux 8")
ROSTER(1,"Eng 1", "")
ROSTER(25,"PE 25", "DC")

// 3. Servo Turnout Definition
SERVO_TURNOUT(200, 101, 450, 110, Slow, "Example slow turnout/point definition")

// 4. Basic Route with Turnouts
ROUTE(1,"Coal Yard exit")
  THROW(1)
  CLOSE(7)
DONE

// 5. Route with Signals and Delays
SIGNAL(22,23,24)
SIGNAL(25,0,26)

ROUTE(1,"Coal Yard exit")
   RED(22)
   THROW(1)
   CLOSE(7)
   DELAY(5000)
   GREEN(25)
DONE

// 6. Turnout Change Automation - Throw
ONTHROW(8)
   THROW(9)
   RED(22)
   DELAY(2000)
   GREEN(25)
DONE

// 7. Turnout Change Automation - Close
ONCLOSE(8)
  CLOSE(9)
  RED(25)
  DELAY(2000)
  GREEN(22)
DONE

// 8. Alternating Lights Sequence
SEQUENCE(66)
  SET(164)
  RESET(165)
  DELAY(500)
  SET(165)
  RESET(164)
  DELAY(500)
FOLLOW(66)

// 9. Station Stop with Sensor
AUTOMATION(4,"Round in circles")
   FWD(50)
   AT(40)
      STOP
      DELAYRANDOM(5000,20000)
      FWD(30)
      AFTER(40)
      FOLLOW(4)

// 10. Station with Signal Control
SIGNAL(22,23,24)
AUTOMATION(4,"Round in circles")
   FWD(50)
   AT(40)
      STOP
      DELAYRANDOM(5000,20000)
      GREEN(22)
      DELAY(2500)
      FWD(30)
      AFTER(40)
      RED(22)
      FOLLOW(4)

// 11. Point-to-Point Shuttle
SEQUENCE(13)
  DELAYRANDOM(10000,20000)
  FWD(50)
  AT(42)
     STOP
     DELAY(15000)
     REV(20)
  AT(41)
     STOP
     FOLLOW(13)

// 12. Shuttle Startup
SENDLOCO(3,13)
DONE

// 13. Multi-Train Block 1 to 2
SEQUENCE(12)
   DELAYRANDOM(10000,20000)
   RESERVE(2)
   CLOSE(1)
   FWD(30)
   AFTER(43)
   FREE(1)
   AT(44)
      FOLLOW(23)

// 14. Multi-Train Block 2 to 3
SEQUENCE(23)
   RESERVE(3)
   CLOSE(2)
   FWD(20)
   AT(42)
      STOP
      FREE(2)
      DELAY(15000)
      FOLLOW(34)

// 15. Multi-Train Block 3 to 4
SEQUENCE(34)
   RESERVE(4)
   THROW(2)
   REV(20)
   AFTER(45)
   FREE(3)
   AT(46)
      FOLLOW(41)

// 16. Multi-Train Block 4 to 1
SEQUENCE(41)
   RESERVE(1)
   THROW(1)
   REV(20)
   AT(41)
      STOP
      FREE(4)
      FOLLOW(12)

// 17. Multi-Train System Startup
RESERVE(1)
RESERVE(3)
SENDLOCO(3,12)
SENDLOCO(17,34)
DONE

// 18. Drive-Away Launch Feature
SEQUENCE(99)
   SIGNAL(22,23,24)
   RED(22)
   AFTER(30)
   UNJOIN
   DELAY(2000)
   AMBER(22)
   AFTER(30)
   READ_LOCO
   GREEN(22)
   JOIN
   START(12)
   FOLLOW(99)

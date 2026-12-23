target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%settings = type { [6 x i32] }
%struct.Particle = type { [8 x i32] }
%"class.StructuredBuffer<Particle>" = type { %struct.Particle }
%"class.RWStructuredBuffer<Particle>" = type { %struct.Particle }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%struct.RWByteAddressBuffer = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }
%dx.types.CBufRet.f32 = type { float, float, float, float }

@alive = addrspace(3) global i32 undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32, %dx.types.Handle, i32, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #3

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #3

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #3

define void @step_main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %7 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %8 = icmp eq i32 %7, 0
  br i1 %8, label %9, label %11

; <label>:9                                       ; preds = %0
  %10 = atomicrmw xchg i32 addrspace(3)* @alive, i32 0 seq_cst
  br label %11

; <label>:11                                      ; preds = %9, %0
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %12 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 1)  ; CBufferLoadLegacy(handle,regIndex)
  %13 = extractvalue %dx.types.CBufRet.i32 %12, 1
  %14 = icmp ult i32 %6, %13
  br i1 %14, label %15, label %72

; <label>:15                                      ; preds = %11
  %16 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 %6, i32 0)  ; BufferLoad(srv,index,wot)
  %17 = extractvalue %dx.types.ResRet.f32 %16, 0
  %18 = extractvalue %dx.types.ResRet.f32 %16, 1
  %19 = extractvalue %dx.types.ResRet.f32 %16, 2
  %20 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 %6, i32 12)  ; BufferLoad(srv,index,wot)
  %21 = extractvalue %dx.types.ResRet.f32 %20, 0
  %22 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 %6, i32 16)  ; BufferLoad(srv,index,wot)
  %23 = extractvalue %dx.types.ResRet.f32 %22, 0
  %24 = extractvalue %dx.types.ResRet.f32 %22, 1
  %25 = extractvalue %dx.types.ResRet.f32 %22, 2
  %26 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %2, i32 %6, i32 28)  ; BufferLoad(srv,index,wot)
  %27 = extractvalue %dx.types.ResRet.i32 %26, 0
  %28 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %29 = extractvalue %dx.types.CBufRet.f32 %28, 0
  %30 = extractvalue %dx.types.CBufRet.f32 %28, 1
  %31 = extractvalue %dx.types.CBufRet.f32 %28, 2
  %32 = extractvalue %dx.types.CBufRet.f32 %28, 3
  %33 = fsub fast float %29, %17
  %34 = fsub fast float %30, %18
  %35 = fsub fast float %31, %19
  %36 = fmul fast float %33, %32
  %37 = fmul fast float %34, %32
  %38 = fmul fast float %35, %32
  %39 = fadd fast float 0.000000e+00, %36
  %40 = fadd fast float 0xC0239999A0000000, %37
  %41 = fadd fast float 0.000000e+00, %38
  %42 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 1)  ; CBufferLoadLegacy(handle,regIndex)
  %43 = extractvalue %dx.types.CBufRet.f32 %42, 0
  %44 = fmul fast float %39, %43
  %45 = fmul fast float %40, %43
  %46 = fmul fast float %41, %43
  %47 = fadd fast float %23, %44
  %48 = fadd fast float %24, %45
  %49 = fadd fast float %25, %46
  %50 = fmul fast float %47, %43
  %51 = fmul fast float %48, %43
  %52 = fmul fast float %49, %43
  %53 = fadd fast float %17, %50
  %54 = fadd fast float %18, %51
  %55 = fadd fast float %19, %52
  %56 = fadd fast float %21, %43
  %57 = and i32 %27, 3
  switch i32 %57, label %64 [
    i32 0, label %58
    i32 1, label %62
    i32 2, label %62
  ]

; <label>:58                                      ; preds = %15
  %59 = fmul fast float %47, 5.000000e-01
  %60 = fmul fast float %48, 5.000000e-01
  %61 = fmul fast float %49, 5.000000e-01
  br label %65

; <label>:62                                      ; preds = %15
  %63 = or i32 %27, 4
  br label %65

; <label>:64                                      ; preds = %15
  br label %65

; <label>:65                                      ; preds = %64, %62, %58
  %66 = phi float [ %56, %58 ], [ %56, %62 ], [ 0.000000e+00, %64 ]
  %67 = phi float [ %59, %58 ], [ %47, %62 ], [ %47, %64 ]
  %68 = phi float [ %60, %58 ], [ %48, %62 ], [ %48, %64 ]
  %69 = phi float [ %61, %58 ], [ %49, %62 ], [ %49, %64 ]
  %70 = phi i32 [ %27, %58 ], [ %63, %62 ], [ %27, %64 ]
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %6, i32 0, float %53, float %54, float %55, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %6, i32 12, float %66, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %6, i32 16, float %67, float %68, float %69, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %3, i32 %6, i32 28, i32 %70, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %71 = atomicrmw add i32 addrspace(3)* @alive, i32 1 seq_cst
  br label %72

; <label>:72                                      ; preds = %65, %11
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  br i1 %8, label %73, label %79

; <label>:73                                      ; preds = %72
  %74 = atomicrmw or i32 addrspace(3)* @alive, i32 0 seq_cst
  %75 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %4, i32 0, i32 0, i32 0, i32 undef, i32 %74)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %76 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 1)  ; CBufferLoadLegacy(handle,regIndex)
  %77 = extractvalue %dx.types.CBufRet.f32 %76, 0
  %78 = bitcast float %77 to i32
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %5, i32 16, i32 undef, i32 %75, i32 %74, i32 %78, i32 undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %79

; <label>:79                                      ; preds = %73, %72
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { noduplicate nounwind }
attributes #2 = { nounwind readonly }
attributes #3 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!15}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{!5, !8, !13, null}
!5 = !{!6}
!6 = !{i32 0, %"class.StructuredBuffer<Particle>"* undef, !"before", i32 0, i32 0, i32 1, i32 12, i32 0, !7}
!7 = !{i32 1, i32 32}
!8 = !{!9, !10, !12}
!9 = !{i32 0, %"class.RWStructuredBuffer<Particle>"* undef, !"after", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!10 = !{i32 1, %"class.RWStructuredBuffer<unsigned int>"* undef, !"total", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !11}
!11 = !{i32 1, i32 4}
!12 = !{i32 2, %struct.RWByteAddressBuffer* undef, !"log", i32 0, i32 2, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!13 = !{!14}
!14 = !{i32 0, %settings* undef, !"settings", i32 0, i32 0, i32 1, i32 24, null}
!15 = !{void ()* @step_main, !"step_main", null, !4, !16}
!16 = !{i32 0, i64 16, i32 4, !17}
!17 = !{i32 16, i32 1, i32 1}

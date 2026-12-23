target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.StructuredBuffer<vector<float, 3> >" = type { <3 x float> }
%struct.ByteAddressBuffer = type { i32 }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind readonly
declare i1 @dx.op.checkAccessFullyMapped.i32(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @gather() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %6 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %4, i32 0)  ; BufferLoad(srv,index,wot)
  %7 = extractvalue %dx.types.ResRet.f32 %6, 0
  %8 = extractvalue %dx.types.ResRet.f32 %6, 1
  %9 = extractvalue %dx.types.ResRet.f32 %6, 2
  %10 = extractvalue %dx.types.ResRet.f32 %6, 4
  %11 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %10)  ; CheckAccessFullyMapped(status)
  %12 = and i1 true, %11
  %13 = zext i1 %12 to i32
  %14 = mul i32 %4, 4
  %15 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %2, i32 %14, i32 undef)  ; BufferLoad(srv,index,wot)
  %16 = extractvalue %dx.types.ResRet.i32 %15, 0
  %17 = extractvalue %dx.types.ResRet.i32 %15, 4
  %18 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %17)  ; CheckAccessFullyMapped(status)
  %19 = and i1 true, %18
  %20 = zext i1 %19 to i32
  %21 = uitofp i32 %16 to float
  %22 = fadd fast float %7, %21
  %23 = fadd fast float %8, %21
  %24 = fadd fast float %9, %21
  %25 = fadd fast float 1.000000e+00, %21
  %26 = mul i32 %5, 4
  %27 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %2, i32 %26, i32 undef)  ; BufferLoad(srv,index,wot)
  %28 = extractvalue %dx.types.ResRet.i32 %27, 0
  %29 = extractvalue %dx.types.ResRet.i32 %27, 1
  %30 = extractvalue %dx.types.ResRet.i32 %27, 2
  %31 = extractvalue %dx.types.ResRet.i32 %27, 4
  %32 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %31)  ; CheckAccessFullyMapped(status)
  %33 = and i1 true, %32
  %34 = zext i1 %33 to i32
  %35 = uitofp i32 %28 to float
  %36 = uitofp i32 %29 to float
  %37 = uitofp i32 %30 to float
  %38 = fadd fast float %22, %35
  %39 = fadd fast float %23, %36
  %40 = fadd fast float %24, %37
  %41 = icmp ne i32 %13, 0
  br i1 %41, label %42, label %44

; <label>:42                                      ; preds = %0
  %43 = icmp ne i32 %20, 0
  br label %44

; <label>:44                                      ; preds = %42, %0
  %45 = phi i1 [ false, %0 ], [ %43, %42 ]
  br i1 %45, label %46, label %48

; <label>:46                                      ; preds = %44
  %47 = icmp ne i32 %34, 0
  br label %48

; <label>:48                                      ; preds = %46, %44
  %49 = phi i1 [ false, %44 ], [ %47, %46 ]
  br i1 %49, label %50, label %51

; <label>:50                                      ; preds = %48
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %4, i32 0, float %38, float %39, float %40, float %25, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %51

; <label>:51                                      ; preds = %50, %48
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!12}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{!5, !9, null, null}
!5 = !{!6, !8}
!6 = !{i32 0, %"class.StructuredBuffer<vector<float, 3> >"* undef, !"items", i32 0, i32 0, i32 1, i32 12, i32 0, !7}
!7 = !{i32 1, i32 12}
!8 = !{i32 1, %struct.ByteAddressBuffer* undef, !"raw", i32 0, i32 1, i32 1, i32 11, i32 0, null}
!9 = !{!10}
!10 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* undef, !"result", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !11}
!11 = !{i32 1, i32 16}
!12 = !{void ()* @gather, !"gather", null, !4, !13}
!13 = !{i32 0, i64 4112, i32 4, !14}
!14 = !{i32 1, i32 1, i32 1}
